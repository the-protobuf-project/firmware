// host.cpp: the host of the tests.
#include "host.hpp"

namespace dial_test {
namespace hl = tpp::firmware::v1::host_link;

bool Host::Start(tpp::link::memory::End end) {
  const tpp::link::Config settings{.names = dial_host_table::kNames, .schema_digest = dial_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf},
                                    .security = ::dial::v1::LinkSecurity()};  // the key of the device, when config/encryption.ini says yes
  auto made = tpp::link::memory::Use(store_, end, settings);
  if (!made) return false;
  conn_ = made.value();
  service_.emplace(hl::Device::Use(conn_, hl::Device::Codecs{}));
  conn_->on_event([this](const tpp::link::Event& e) { opened = opened || e.code == tpp::link::Ev::Open; });
  return service_->PublishEvent().Subscribe([this](const Event& e) {
    if (nevents < kEvents) events[nevents++] = e;
  }).ok();
}

tpp::link::Status Host::send(const Request& request, std::uint64_t now) {
  answer = Answer{};
  auto c = service_->ExecuteCommand().Call(request, [this](const tpp::link::Outcome<Response>& o) { Take(o); }, now);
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

}  // namespace dial_test
