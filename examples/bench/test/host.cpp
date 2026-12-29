// host.cpp: the host of the tests.
#include "host.hpp"

namespace bench_test {
namespace hl = tpp::firmware::v1::host_link;

bool Host::Start(tpp::link::memory::End end) {
  end_ = end;
  const tpp::link::Config settings{.names = bench_host_table::kNames, .schema_digest = bench_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf},
                                    .security = ::bench::LinkSecurity()};  // the key of the device, when config/encryption.ini says yes
  auto made = tpp::link::memory::Use(store_, end, settings);
  if (!made) return false;
  conn_ = made.value();
  service_.emplace(hl::Device::Use(conn_, hl::Device::Codecs{}));
  conn_->on_event([this](const tpp::link::Event& e) { opened = opened || e.code == tpp::link::Ev::Open; });
  return service_->PublishEvent().Subscribe([this](const Event& e) {
    if (nevents < kEvents) events[nevents++] = e;
  }).ok();
}

bool Host::Reopen() {
  call_ = tpp::link::Call{};  // a handle of the old session must not cancel a call of the new one (same storage, same slot)
  conn_.close();
  service_.reset();
  opened = false;
  return Start(end_);
}

tpp::link::Status Host::send(const Request& request, std::uint64_t now) {
  answer = Answer{};
  auto c = service_->ExecuteCommand().Call(request, [this](const tpp::link::Outcome<Response>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

tpp::link::Status Host::send_raw(const Raw& bytes, std::uint64_t now) {
  answer = Answer{};
  constexpr tpp::link::Method<Raw, Response> kRawCommand{.id = hl::kExecuteCommand.id, .channel = hl::kExecuteCommand.channel};
  auto c = conn_->call(kRawCommand, bytes, 1000, [this](const tpp::link::Outcome<Response>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

int Host::count(pb_size_t tag) const {
  int n = 0;
  for (std::size_t i = 0; i < nevents; ++i) n += events[i].which_event == tag ? 1 : 0;
  return n;
}

Event Host::last(pb_size_t tag) const {
  Event found = tpp_firmware_v1_PublishEventRequest_init_zero;
  for (std::size_t i = 0; i < nevents; ++i) {
    if (events[i].which_event == tag) found = events[i];
  }
  return found;
}

}  // namespace bench_test
