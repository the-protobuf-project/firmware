// host.cpp: the host of the tests.
#include "host.hpp"

#include <cstring>

namespace gadget_test {
namespace hl = gadget::v1::host_link;

bool Host::Start(tpp::link::memory::End end) {
  const tpp::link::Config settings{.names = gadget_host_table::kNames, .schema_digest = gadget_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf},
                                    .security = gadget::v1::LinkSecurity()};  // the key of the device, when config/encryption.ini says yes
  auto made = tpp::link::memory::Use(store_, end, settings);
  if (!made) return false;
  conn_ = made.value();
  service_.emplace(hl::Gadget::Use(conn_, hl::Gadget::Codecs{}));
  conn_->on_event([this](const tpp::link::Event& e) { opened = opened || e.code == tpp::link::Ev::Open; });
  return service_->status().ok();
}

void Host::Take(const tpp::link::Outcome<gadget::v1::GadgetState>& o) {
  answer.done = true;
  answer.status = o.status;
  answer.presses = o.value.presses;
  answer.releases = o.value.releases;
  answer.sensor_mv = o.value.sensor_mv;
  answer.dim_permille = o.value.dim_permille;
}

tpp::link::Status Host::get(std::uint64_t now) {
  answer = Answer{};
  gadget::v1::GetGadgetStateRequest request = gadget_v1_GetGadgetStateRequest_init_zero;
  std::memcpy(request.name, "gadgetState", 12);
  auto c = service_->GetGadgetState().Call(request, [this](const tpp::link::Outcome<gadget::v1::GadgetState>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

tpp::link::Status Host::adjust_dimmer(std::int32_t permille, std::uint64_t now) {
  answer = Answer{};
  gadget::v1::AdjustDimmerRequest request = gadget_v1_AdjustDimmerRequest_init_zero;
  std::memcpy(request.name, "gadgetState", 12);
  request.dim_permille = permille;
  auto c = service_->AdjustDimmer().Call(request, [this](const tpp::link::Outcome<gadget::v1::GadgetState>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

}  // namespace gadget_test
