// blink_host.table.hpp, for a test: the generated table of the host as it is after a method was removed from link.lock. Each removed id takes one entry of the handler
// table of a link, so a host program whose limits do not count them never opens. The id marked here is one that the host of Blink does not use (Device.PublishEvent).
// CMakeLists.txt puts this folder in front of gen/test.
#pragma once
#define kRetired kRetiredOfBlink
#include "../../gen/test/blink_host.table.hpp"
#undef kRetired
namespace blink_host_table {
/// The ids of the removed entries.
inline constexpr std::array<std::uint32_t, 1> kRetired{33};
}  // namespace blink_host_table
