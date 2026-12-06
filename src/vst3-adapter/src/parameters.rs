//! Version1 explicit VST3 IDs over the shared named physical-value policy.
use dandrum_trigger_host::parameters::{
    LEGACY_ADVANCED_DRUMS_SLOTS, ParameterError, PublicParameter,
};
pub(crate) const IDS: [(u32, &str); 23] = LEGACY_ADVANCED_DRUMS_SLOTS;
pub(crate) fn index(id: u32) -> Option<usize> {
    IDS.iter().position(|(candidate, _)| *candidate == id)
}
pub(crate) fn ordered(source: &[PublicParameter]) -> Result<Vec<PublicParameter>, ParameterError> {
    if source.len() != IDS.len() {
        return Err(ParameterError::InvalidSurface);
    }
    IDS.iter()
        .map(|(slot, name)| {
            source
                .iter()
                .find(|p| p.id == *name && p.host_slot == *slot)
                .cloned()
                .ok_or(ParameterError::InvalidSurface)
        })
        .collect()
}
