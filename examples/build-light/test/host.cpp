// host.cpp: the host of the tests.
#include "host.hpp"

#include <cstring>

namespace buildlight_test {
namespace hl = buildlight::v1::host_link;
using buildlight::v1::Light;

bool Host::Start(tpp::link::memory::End end) {
  end_ = end;
  tpp::link::Config settings{.names = buildlight_host_table::kNames, .schema_digest = buildlight_host_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
  if (!keyless) settings.security = buildlight::v1::LinkSecurity();  // the key of the device, when it has one
  auto made = keyless ? tpp::link::memory::Use(keyless_store_, end, settings) : tpp::link::memory::Use(store_, end, settings);
  if (!made) return false;
  conn_ = made.value();
  service_.emplace(hl::BuildLight::Use(conn_, hl::BuildLight::Codecs{}));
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

tpp::link::Status Host::report(int phase, const char* build, std::uint64_t now, const char* name) {
  answer = Answer{};
  buildlight::v1::ReportBuildRequest request = buildlight_v1_ReportBuildRequest_init_zero;
  std::strncpy(request.name, name, sizeof request.name - 1);
  std::strncpy(request.build, build, sizeof request.build - 1);
  request.phase = static_cast<buildlight_v1_Light_Phase>(phase);
  auto c = service_->ReportBuild().Call(request, [this](const tpp::link::Outcome<Light>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

tpp::link::Status Host::get(std::uint64_t now) {
  answer = Answer{};
  buildlight::v1::GetLightRequest request = buildlight_v1_GetLightRequest_init_zero;
  std::memcpy(request.name, "light", 6);
  auto c = service_->GetLight().Call(request, [this](const tpp::link::Outcome<Light>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

tpp::link::Status Host::report_raw(const Raw& bytes, std::uint64_t now) {
  answer = Answer{};
  constexpr tpp::link::Method<Raw, Light> kReport{.id = hl::kReportBuild.id, .channel = hl::kReportBuild.channel};
  auto c = conn_->call(kReport, bytes, 1000, [this](const tpp::link::Outcome<Light>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

tpp::link::Status Host::color(std::int32_t hue, std::int32_t saturation, std::int32_t brightness, std::uint64_t now, const char* name) {
  answer = Answer{};
  buildlight::v1::ShowColorRequest request = buildlight_v1_ShowColorRequest_init_zero;
  std::strncpy(request.name, name, sizeof request.name - 1);
  request.has_color = true;
  request.color = {hue, saturation, brightness};
  auto c = service_->ShowColor().Call(request, [this](const tpp::link::Outcome<Light>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

tpp::link::Status Host::color_raw(const Raw& bytes, std::uint64_t now) {
  answer = Answer{};
  constexpr tpp::link::Method<Raw, Light> kShow{.id = hl::kShowColor.id, .channel = hl::kShowColor.channel};
  auto c = conn_->call(kShow, bytes, 1000, [this](const tpp::link::Outcome<Light>& o) { Take(o); }, now);
  if (c) call_ = std::move(c.value());
  return c.status();
}

}  // namespace buildlight_test
