//! Resolution and loading of the file resources a patch references.

use super::PreparationContext;
use crate::diagnostics;
use crate::diagnostics::{Diagnostic, Severity};
use crate::kernel::{ResourceKind, ResourceOrigin, ResourceRef};
use crate::sample::LoadedSample;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedResource {
    kind: ResourceKind,
    canonical_path: PathBuf,
    sample: Arc<LoadedSample>,
}

impl ResolvedResource {
    pub fn kind(&self) -> ResourceKind {
        self.kind
    }

    pub fn canonical_path(&self) -> &Path {
        &self.canonical_path
    }

    pub fn sample(&self) -> &LoadedSample {
        &self.sample
    }

    pub(super) fn shared_sample(&self) -> Arc<LoadedSample> {
        Arc::clone(&self.sample)
    }

    #[cfg(test)]
    pub(super) fn shares_data_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.sample, &other.sample)
    }
}

pub struct ResourceResolver<'a> {
    context: &'a PreparationContext,
    loaded: BTreeMap<(PathBuf, u64, bool), Arc<LoadedSample>>,
}

impl<'a> ResourceResolver<'a> {
    pub fn new(context: &'a PreparationContext) -> Self {
        Self {
            context,
            loaded: BTreeMap::new(),
        }
    }

    pub fn loaded_resource_count(&self) -> usize {
        self.loaded.len()
    }

    pub fn resolve(
        &mut self,
        reference: &ResourceRef,
    ) -> Result<ResolvedResource, diagnostics::Diagnostics> {
        self.resolve_with_rate_policy(reference, true)
    }

    pub(super) fn resolve_with_rate_policy(
        &mut self,
        reference: &ResourceRef,
        require_matching_rate: bool,
    ) -> Result<ResolvedResource, diagnostics::Diagnostics> {
        if reference.path().is_absolute()
            || reference
                .path()
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
        {
            return Err(resource_path_escape(reference, None));
        }

        if matches!(reference.origin(), ResourceOrigin::Document)
            && (is_selected_reference(reference.path())
                || self.context.selected_samples.contains_key(reference.path()))
        {
            let snapshot = self
                .context
                .selected_samples
                .get(reference.path())
                .ok_or_else(|| {
                    resource_load_failed(
                        reference,
                        reference.path(),
                        "selected sample authority is unavailable",
                    )
                })?;
            if is_selected_reference(reference.path())
                && reference.path() != Path::new(snapshot.resource_id())
            {
                return Err(resource_load_failed(
                    reference,
                    reference.path(),
                    "selected content identity does not match its path",
                ));
            }
            if reference.kind() != ResourceKind::Sample {
                return Err(resource_load_failed(
                    reference,
                    reference.path(),
                    "selected content is a sample",
                ));
            }
            if require_matching_rate
                && f64::from(snapshot.sample().sample_rate_hz()) != self.context.sample_rate_hz()
            {
                return Err(resource_load_failed(
                    reference,
                    reference.path(),
                    "selected sample rate does not match render rate",
                ));
            }
            let key = (
                reference.path().to_owned(),
                self.context.sample_rate_hz().to_bits(),
                require_matching_rate,
            );
            let sample = Arc::clone(
                self.loaded
                    .entry(key)
                    .or_insert_with(|| snapshot.shared_sample()),
            );
            return Ok(ResolvedResource {
                kind: reference.kind(),
                canonical_path: reference.path().to_owned(),
                sample,
            });
        }

        let origin_root = match reference.origin() {
            ResourceOrigin::Document => self.context.document_root(),
            ResourceOrigin::Package(root) => root,
        };
        let canonical_root = origin_root.canonicalize().map_err(|error| {
            resource_load_failed(
                reference,
                origin_root,
                format!("failed to resolve resource root: {error}"),
            )
        })?;
        let joined = canonical_root.join(reference.path());
        let canonical_path = joined.canonicalize().map_err(|error| {
            resource_load_failed(
                reference,
                &joined,
                format!("failed to resolve resource path: {error}"),
            )
        })?;
        if !canonical_path.starts_with(&canonical_root) {
            return Err(resource_path_escape(reference, Some(&canonical_path)));
        }

        let key = (
            canonical_path.clone(),
            self.context.sample_rate_hz().to_bits(),
            require_matching_rate,
        );
        let sample = if let Some(sample) = self.loaded.get(&key) {
            Arc::clone(sample)
        } else {
            let loaded = crate::audio_loading::load_pcm_wav_any_rate(&canonical_path)
                .and_then(|loaded| {
                    if require_matching_rate
                        && f64::from(loaded.sample_rate_hz()) != self.context.sample_rate_hz()
                    {
                        Err(format!(
                            "sample-rate mismatch: asset is {} Hz, render is {} Hz",
                            loaded.sample_rate_hz(),
                            self.context.sample_rate_hz()
                        ))
                    } else {
                        Ok(loaded)
                    }
                })
                .map_err(|message| resource_load_failed(reference, &canonical_path, message))?;
            let sample = Arc::new(LoadedSample::from_loaded_audio(loaded));
            self.loaded.insert(key, Arc::clone(&sample));
            sample
        };

        Ok(ResolvedResource {
            kind: reference.kind(),
            canonical_path,
            sample,
        })
    }
}

fn is_selected_reference(path: &Path) -> bool {
    path.to_str()
        .and_then(|path| path.strip_prefix("selected/"))
        .and_then(|name| name.strip_suffix(".wav"))
        .is_some_and(|hash| {
            hash.len() == 64
                && hash
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
}

fn resource_path_escape(
    reference: &ResourceRef,
    canonical_path: Option<&Path>,
) -> diagnostics::Diagnostics {
    let actual = canonical_path.unwrap_or_else(|| reference.path());
    Diagnostic::new(
        diagnostics::error_codes::KERNEL_RESOURCE_PATH_ESCAPE,
        Severity::Error,
        format!(
            "resource path '{}' escapes its authoring root",
            reference.path().display()
        ),
    )
    .with_expected("a relative canonical path beneath the authoring root")
    .with_actual(actual.display().to_string())
    .into()
}

fn resource_load_failed(
    reference: &ResourceRef,
    path: &Path,
    message: impl fmt::Display,
) -> diagnostics::Diagnostics {
    Diagnostic::new(
        diagnostics::error_codes::KERNEL_RESOURCE_LOAD_FAILED,
        Severity::Error,
        format!(
            "failed to load {} resource '{}' at {}: {message}",
            reference.kind(),
            reference.path().display(),
            path.display()
        ),
    )
    .with_actual(path.display().to_string())
    .into()
}
