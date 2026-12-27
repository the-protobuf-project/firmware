// The four device functions that every form calls. The same for all forms.
// Declared only, so the size of their code is not in any number.
#pragma once
#include <cstdint>

namespace stub {
struct Info {
  const char* model;     // at most 32 bytes
  const char* firmware;  // at most 16 bytes
  int reset_reason;      // 0..5, the numbers of ResetReason
};
Info get_info();
bool read_pin(int pin, bool& high);  // false: the pin cannot be used
bool write_pin(int pin, bool high);  // false: the pin cannot be used
void restart_in(std::uint32_t ms);   // returns at once; the restart comes later
}  // namespace stub
