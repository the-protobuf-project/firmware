// more_commands.hpp: short ways to write the analog, PWM and setting commands, and to read their answers.
#ifndef BENCH_TEST_MORE_COMMANDS_HPP_
#define BENCH_TEST_MORE_COMMANDS_HPP_

#include <cstring>

#include "rig.hpp"
#include "tpp/hw_sim_analog.hpp"

namespace bench_test {

using Value = tpp_firmware_v1_SettingValue;  ///< The value of a setting.

/// pin_setup of a PWM output.
inline Request SetupPwm(std::int32_t pin, std::int32_t hz = 0, tpp_firmware_v1_Level safe = tpp_firmware_v1_Level_LEVEL_UNSPECIFIED) {
  Request q = Setup(pin, tpp_firmware_v1_PinMode_PIN_MODE_PWM_OUTPUT, safe);
  q.command.pin_setup.pwm_hz = hz;
  return q;
}
/// pin_setup of an analog input.
inline Request SetupAnalog(std::int32_t pin) { return Setup(pin, tpp_firmware_v1_PinMode_PIN_MODE_ANALOG_INPUT); }
/// pwm_write.
inline Request Pwm(std::int32_t pin, std::int32_t permille) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_pwm_write_tag);
  q.command.pwm_write = {pin, permille};
  return q;
}
/// analog_read.
inline Request Analog(std::int32_t pin) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_analog_read_tag);
  q.command.analog_read.pin = pin;
  return q;
}
/// The status of a reply of pin_setup, analog_read or pwm_write.
inline int Status(const Response& r) {
  if (r.which_reply == tpp_firmware_v1_ExecuteCommandResponse_pin_setup_tag) return static_cast<int>(r.reply.pin_setup.status);
  if (r.which_reply == tpp_firmware_v1_ExecuteCommandResponse_analog_read_tag) return static_cast<int>(r.reply.analog_read.status);
  return r.which_reply == tpp_firmware_v1_ExecuteCommandResponse_pwm_write_tag ? static_cast<int>(r.reply.pwm_write.status) : -1;
}

/// A yes or no.
inline Value Flag(bool on) {
  Value v = tpp_firmware_v1_SettingValue_init_zero;
  v.which_value = tpp_firmware_v1_SettingValue_flag_tag;
  v.value.flag = on;
  return v;
}
/// A signed number.
inline Value Signed(std::int32_t n) {
  Value v = tpp_firmware_v1_SettingValue_init_zero;
  v.which_value = tpp_firmware_v1_SettingValue_signed_value_tag;
  v.value.signed_value = n;
  return v;
}
/// An unsigned number.
inline Value Unsigned(std::int64_t n) {
  Value v = tpp_firmware_v1_SettingValue_init_zero;
  v.which_value = tpp_firmware_v1_SettingValue_unsigned_value_tag;
  v.value.unsigned_value = n;
  return v;
}
/// The characters of text, at most 16.
inline Value Bytes(const char* text) {
  Value v = tpp_firmware_v1_SettingValue_init_zero;
  v.which_value = tpp_firmware_v1_SettingValue_bytes_value_tag;
  v.value.bytes_value.size = static_cast<pb_size_t>(std::strlen(text));
  std::memcpy(v.value.bytes_value.bytes, text, std::strlen(text));
  return v;
}
/// setting_read.
inline Request ReadSetting(std::int32_t number) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_setting_read_tag);
  q.command.setting_read.number = number;
  return q;
}
/// setting_write.
inline Request WriteSetting(std::int32_t number, const Value& value) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_setting_write_tag);
  q.command.setting_write.number = number;
  q.command.setting_write.has_value = true;
  q.command.setting_write.value = value;
  return q;
}
/// setting_list.
inline Request ListSettings(std::int32_t last) {
  Request q = Command(tpp_firmware_v1_ExecuteCommandRequest_setting_list_tag);
  q.command.setting_list.last_number = last;
  return q;
}

}  // namespace bench_test

#endif  // BENCH_TEST_MORE_COMMANDS_HPP_
