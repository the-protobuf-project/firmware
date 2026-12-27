// Checks that the proto cannot make (buf.validate is not run by Link). The same for all forms.
#pragma once
#include <cstdint>

// The rule for sizes: a buffer is as large as Link's bound (kXxxMaxSize, from buf.validate); nanopb's
// struct size (xxx_size) must be at least as large, so the struct holds every message the proto allows.
#define TPP_NB_HOLDS_LINK(nanopb_size, link_size) \
  static_assert((nanopb_size) >= (link_size), #nanopb_size " is below Link's bound " #link_size)

namespace shared {
constexpr bool pin_ok(int pin) { return pin >= 0 && pin <= 48; }
// A google.protobuf.Duration of at most 60 s, as milliseconds. False when it is outside.
constexpr bool delay_ms(std::int64_t seconds, std::int32_t nanos, std::uint32_t& ms) {
  if (seconds < 0 || nanos < 0 || nanos > 999999999 || seconds > 60 || (seconds == 60 && nanos > 0)) return false;
  ms = static_cast<std::uint32_t>(seconds * 1000 + nanos / 1000000);
  return true;
}
}  // namespace shared
