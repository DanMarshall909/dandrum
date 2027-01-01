#pragma once

#include "NoteSchedulerBindings.h"

/// The C interface of the Rust crate `src/studio`, which holds the note scheduler's as well.
extern "C"
{
/// A text that is the caller's to give back to `studio_text_free`, once.
struct StudioText
{
    bool isError;
    char* text;
};

/// Reads the studio in `folder`, a path as UTF-8: its description as JSON, or why it is refused.
StudioText studio_read (const char* folder);
void studio_text_free (char* text);
}
