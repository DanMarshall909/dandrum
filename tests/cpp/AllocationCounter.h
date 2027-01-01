#pragma once

// Counts what is allocated while `countAllocations` is set, for tests of what the audio thread runs. Include it in
// one source of a program.
#include <atomic>
#include <cstdlib>
#include <new>

namespace
{
std::atomic<bool> countAllocations { false };
std::atomic<int> allocations { 0 };
} // namespace

#if defined(__GLIBC__)
// JUCE's buffers and the engine allocate through these, not only operator new.
extern "C"
{
void* __libc_malloc (std::size_t);
void* __libc_calloc (std::size_t, std::size_t);
void* __libc_realloc (void*, std::size_t);
void __libc_free (void*);

static void countCall()
{
    if (countAllocations.load())
        ++allocations;
}
void* malloc (std::size_t size) noexcept
{
    countCall();
    return __libc_malloc (size);
}
void* calloc (std::size_t count, std::size_t size) noexcept
{
    countCall();
    return __libc_calloc (count, size);
}
void* realloc (void* memory, std::size_t size) noexcept
{
    countCall();
    return __libc_realloc (memory, size);
}
void free (void* memory) noexcept
{
    if (memory != nullptr)
        countCall();
    __libc_free (memory);
}
}
#endif
