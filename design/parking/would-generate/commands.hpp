// WRITTEN BY HAND in this sketch. A later generator would write it from device.proto and firmware.yaml, which says which general commands this product serves
// ("serve: setting_read, setting_write"). It answers ExecuteCommand: setting_read and setting_write by field number over the table of settings.hpp; every other member
// (and a request with none) gets the member "unknown" with the status UNIMPLEMENTED, as device.proto says for a command that the device does not know.
// The application may have settings_allowed(const Settings&) (the new set must keep an order) and settings_changed() (called after a write that was stored).
#ifndef PARKING_V1_COMMANDS_HPP_
#define PARKING_V1_COMMANDS_HPP_

#include <cstddef>
#include <cstdint>

#include "settings.hpp"

namespace parking::v1::commands {

using Request = tpp::firmware::v1::ExecuteCommandRequest;    ///< The input of ExecuteCommand.
using Response = tpp::firmware::v1::ExecuteCommandResponse;  ///< The result of ExecuteCommand.

/// How a command ended, as a google.rpc.Code and a text of at most 24 bytes.
struct Ending {
  google_rpc_Code code;  ///< The status.
  const char* text;      ///< The text for a person.
};

/// Copies text into a text field of a reply, cut to what the field holds (the .options file of Link gives it max_length 24).
template <std::size_t N>
void Say(char (&field)[N], const char* text) {
  std::size_t i = 0;
  for (; text[i] != '\0' && i + 1 < N; ++i) field[i] = text[i];
  field[i] = '\0';
}

/// Puts the ending into the status and the text of a reply.
template <class Reply>
void Finish(Reply& reply, const Ending& e) {
  reply.status = e.code;
  Say(reply.text, e.text);
}

/// How a setting operation ended, as the standard service says it.
constexpr Ending EndingOf(tpp::fw::SettingStatus s) {
  switch (s) {
    case tpp::fw::SettingStatus::Ok: return {google_rpc_Code_OK, ""};
    case tpp::fw::SettingStatus::NotFound: return {google_rpc_Code_NOT_FOUND, "no such setting"};
    case tpp::fw::SettingStatus::OutOfRange: return {google_rpc_Code_OUT_OF_RANGE, "out of range"};
    case tpp::fw::SettingStatus::Refused: return {google_rpc_Code_FAILED_PRECONDITION, "not allowed"};
  }
  return {google_rpc_Code_INTERNAL, "internal"};
}

/// setting_read: the value of one setting, as the signed member of SettingValue (every setting of this product is an int32).
template <class App>
void Read(const App& app, const tpp::firmware::v1::SettingReadCommand& in, Response& out) {
  out.which_reply = tpp_firmware_v1_ExecuteCommandResponse_setting_read_tag;
  tpp::firmware::v1::SettingReadReply& reply = out.reply.setting_read;
  std::int32_t value = 0;
  const tpp::fw::SettingStatus st = kSettingTable.read(app.settings, static_cast<std::uint32_t>(in.number), value);
  Finish(reply, EndingOf(st));
  if (st != tpp::fw::SettingStatus::Ok) return;
  reply.has_value = true;
  reply.value.which_value = tpp_firmware_v1_SettingValue_signed_value_tag;
  reply.value.value.signed_value = value;
}

/// setting_write: checks the member, the number and the range, asks the application, stores, and tells the application.
template <class App>
void Write(App& app, const tpp::firmware::v1::SettingWriteCommand& in, Response& out) {
  out.which_reply = tpp_firmware_v1_ExecuteCommandResponse_setting_write_tag;
  tpp::firmware::v1::SettingWriteReply& reply = out.reply.setting_write;
  if (!in.has_value || in.value.which_value != tpp_firmware_v1_SettingValue_signed_value_tag) {
    Finish(reply, {google_rpc_Code_INVALID_ARGUMENT, "wrong value type"});
    return;
  }
  const auto allowed = [&app](const Settings& next) {
    if constexpr (requires { app.settings_allowed(next); }) {
      return app.settings_allowed(next);
    } else {
      return true;
    }
  };
  const tpp::fw::SettingStatus st = kSettingTable.write(app.settings, static_cast<std::uint32_t>(in.number), in.value.value.signed_value, allowed);
  Finish(reply, EndingOf(st));
  if constexpr (requires { app.settings_changed(); }) {
    if (st == tpp::fw::SettingStatus::Ok) app.settings_changed();
  }
}

/// Answers a command that the device does not know.
inline void Unknown(Response& out) {
  out.which_reply = tpp_firmware_v1_ExecuteCommandResponse_unknown_tag;
  Finish(out.reply.unknown, {google_rpc_Code_UNIMPLEMENTED, "unknown command"});
}

/// Answers one ExecuteCommand request. out must be zero (tpp_firmware_v1_ExecuteCommandResponse_init_zero).
template <class App>
void Execute(App& app, const Request& in, Response& out) {
  switch (in.which_command) {
    case tpp_firmware_v1_ExecuteCommandRequest_setting_read_tag: Read(app, in.command.setting_read, out); return;
    case tpp_firmware_v1_ExecuteCommandRequest_setting_write_tag: Write(app, in.command.setting_write, out); return;
    default: Unknown(out); return;
  }
}

}  // namespace parking::v1::commands

#endif  // PARKING_V1_COMMANDS_HPP_
