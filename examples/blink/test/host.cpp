// host.cpp: the host of the tests.
#include "host.hpp"

#include <cstring>

namespace blink_test {
namespace hl = blink::v1::host_link;

bool Host::Start(tpp::link::memory::End end) {
  end_ = end;
  const tpp::link::Config settings{.names = blink_host_table::kNames, .schema_digest = blink_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
  auto made = tpp::link::memory::Use(store_, end, settings);
  if (!made) return false;
  conn_ = made.value();
  service_.emplace(hl::Blink::Use(conn_, hl::Blink::Codecs{}));
  conn_->on_event([this](const tpp::link::Event& e) { opened = opened || e.code == tpp::link::Ev::Open; });
  return service_->status().ok();
}

bool Host::Reopen() {
  call_ = tpp::link::Call{};  // a handle of the old session must not cancel a call of the new one (same storage, same slot)
  conn_.close();
  service_.reset();
  opened = false;
  return Start(end_);
}

void Host::Take(const tpp::link::Outcome<blink::v1::Led>& o) {
  answer.done = true;
  answer.status = o.status;
  answer.on = o.value.on;
  std::memcpy(answer.name, o.value.name, sizeof answer.name);
}

tpp::link::Status Host::switch_led(bool on, std::uint64_t now) {
  answer = Answer{};
  blink::v1::SwitchLedRequest request = blink_v1_SwitchLedRequest_init_zero;
  std::memcpy(request.name, "led", 4);
  request.on = on;
  auto c = service_->SwitchLed().Call(request, [this](const tpp::link::Outcome<blink::v1::Led>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

tpp::link::Status Host::get_led(std::uint64_t now) {
  answer = Answer{};
  blink::v1::GetLedRequest request = blink_v1_GetLedRequest_init_zero;
  std::memcpy(request.name, "led", 4);
  auto c = service_->GetLed().Call(request, [this](const tpp::link::Outcome<blink::v1::Led>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

tpp::link::Status Host::switch_named(const char* name, std::uint64_t now) {
  answer = Answer{};
  blink::v1::SwitchLedRequest request = blink_v1_SwitchLedRequest_init_zero;
  std::strncpy(request.name, name, sizeof request.name - 1);
  request.on = true;
  auto c = service_->SwitchLed().Call(request, [this](const tpp::link::Outcome<blink::v1::Led>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

tpp::link::Status Host::call_standard(std::uint64_t now) {
  answer = Answer{};
  constexpr tpp::link::Method<blink::v1::GetLedRequest, blink::v1::Led> kExecuteCommand{.id = 32, .channel = 2};
  auto c = conn_->call(kExecuteCommand, blink::v1::GetLedRequest{}, 1000, [this](const tpp::link::Outcome<blink::v1::Led>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

tpp::link::Status Host::call_unknown_id(std::uint64_t now) {
  answer = Answer{};
  constexpr tpp::link::Method<blink::v1::GetLedRequest, blink::v1::Led> kNoSuchMethod{.id = 99, .channel = 2};
  auto c = conn_->call(kNoSuchMethod, blink::v1::GetLedRequest{}, 1000, [this](const tpp::link::Outcome<blink::v1::Led>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

tpp::link::Status Host::call_raw(const Raw& bytes, std::uint64_t now) {
  answer = Answer{};
  constexpr tpp::link::Method<Raw, blink::v1::Led> kSwitchWithRawBytes{.id = hl::kSwitchLed.id, .channel = hl::kSwitchLed.channel};
  auto c = conn_->call(kSwitchWithRawBytes, bytes, 1000, [this](const tpp::link::Outcome<blink::v1::Led>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

}  // namespace blink_test
