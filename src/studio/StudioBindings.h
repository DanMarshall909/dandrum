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

/// A program that runs beside the host and is talked to in lines of text.
struct StudioProcess;
/// Is given each line a program prints and then null once, on a thread of its own. The text lasts for the call.
using StudioHearLine = void (*) (void* context, const char* line);

/// Starts `program` with a file and one argument for it, or gives null and why in `refusal`. `context` must be usable on another
/// thread until `studio_process_end` has returned.
StudioProcess* studio_process_start (const char* program, const char* file, const char* argument, StudioHearLine hear,
                                     void* context, StudioText* refusal);
/// Hands over a line without waiting. False if the program has ended or is far behind in reading.
bool studio_process_send (const StudioProcess* process, const char* line);
/// Ends the program and waits until nothing more is heard from it. Not to be called from `hear`.
void studio_process_end (StudioProcess* process);
}
