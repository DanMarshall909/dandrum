#pragma once

/// Rules every Dandrum host keeps for notes played from a page.
namespace dandrum::web
{
/// A page's notes end when the host has heard no note call and no heartbeat
/// from it for this long. Pages send a heartbeat each second while a note is held.
inline constexpr double noteLeaseMilliseconds = 2000.0;
} // namespace dandrum::web
