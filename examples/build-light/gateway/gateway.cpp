// light_gateway: the bridge between a backend and the light. It serves the service BuildLight of buildlight.proto over gRPC, and answers each call by making the same call
// to the board over Link. "light_gateway LISTEN_PORT SERIAL_PORT", for example: light_gateway 50051 /dev/NAME. The board may come and go.
//
// It listens on 127.0.0.1 and nowhere else: the gRPC side has no TLS and no sign-in, so only this computer may call it.
#include <grpcpp/ext/proto_server_reflection_plugin.h>
#include <grpcpp/grpcpp.h>

#include <csignal>
#include <cstdio>
#include <cstdlib>
#include <memory>
#include <string>

#include "buildlight/v1/buildlight.grpc.pb.h"
#include "device_link.hpp"

namespace {
using buildlight::v1::Light;

/// A refusal of the backend's request; the board is not asked.
grpc::Status Refuse(const char* why) { return {grpc::StatusCode::INVALID_ARGUMENT, why}; }

/// Turns the board's answer into gRPC's: the codes have the same names, so the backend sees the same reason as a program on the serial line would.
grpc::Status Reply(const LightAnswer& answer, Light* light) {
  if (answer.code == 0) {
    light->set_name("light");
    light->set_phase(static_cast<Light::Phase>(answer.phase));
    light->set_build(answer.build);
    if (answer.chosen) {
      light->mutable_color()->set_hue_degrees(answer.hue);
      light->mutable_color()->set_saturation_percent(answer.saturation);
      light->mutable_color()->set_brightness_percent(answer.brightness);
    }
    return grpc::Status::OK;
  }
  if (answer.code == 14) return {grpc::StatusCode::UNAVAILABLE, "the light is not there"};
  if (answer.code == 4) return {grpc::StatusCode::DEADLINE_EXCEEDED, "the light did not answer in time"};
  return {answer.code <= 16 ? static_cast<grpc::StatusCode>(answer.code) : grpc::StatusCode::UNKNOWN, "the light refused or failed the call"};
}

/// The service of buildlight.proto, answered by the board.
class Gateway final : public buildlight::v1::BuildLight::Service {
 public:
  /// Serves the light behind device, which outlives this.
  explicit Gateway(DeviceLink& device) : device_(device) {}

  /// GetLight over gRPC becomes GetLight over Link.
  grpc::Status GetLight(grpc::ServerContext*, const buildlight::v1::GetLightRequest* request, Light* light) override {
    if (request->name() != "light") return Refuse("the name of the light is \"light\"");
    return Reply(device_.GetLight(), light);
  }

  /// ReportBuild over gRPC becomes ReportBuild over Link. The bounds of the proto are checked here: past them the board could only say "invalid".
  grpc::Status ReportBuild(grpc::ServerContext*, const buildlight::v1::ReportBuildRequest* request, Light* light) override {
    if (request->name() != "light") return Refuse("the name of the light is \"light\"");
    if (request->phase() == Light::PHASE_UNSPECIFIED || !Light::Phase_IsValid(request->phase())) return Refuse("phase is RUNNING, PASSED, FAILED or CLEARED");
    if (request->build().size() > 32 || request->build().find('\0') != std::string::npos) return Refuse("build has at most 32 bytes and no zero byte");
    return Reply(device_.ReportBuild(request->phase(), request->build()), light);
  }

  /// ShowColor over gRPC becomes ShowColor over Link, with the bounds of the proto checked here.
  grpc::Status ShowColor(grpc::ServerContext*, const buildlight::v1::ShowColorRequest* request, Light* light) override {
    if (request->name() != "light") return Refuse("the name of the light is \"light\"");
    if (!request->has_color()) return Refuse("color is not set");
    const Light::Color& c = request->color();
    if (c.hue_degrees() < 0 || c.hue_degrees() > 359) return Refuse("hue_degrees is 0 to 359");
    if (c.saturation_percent() < 0 || c.saturation_percent() > 100) return Refuse("saturation_percent is 0 to 100");
    if (c.brightness_percent() < 0 || c.brightness_percent() > 100) return Refuse("brightness_percent is 0 to 100");
    return Reply(device_.ShowColor(c.hue_degrees(), c.saturation_percent(), c.brightness_percent()), light);
  }

 private:
  DeviceLink& device_;
};
}  // namespace

/// Serves until SIGINT or SIGTERM, then says goodbye to the light. 2 for a wrong call; 1 when it cannot listen.
int main(int argc, char** argv) {
  char* rest = nullptr;
  const long listen = argc == 3 && argv[1][0] >= '0' && argv[1][0] <= '9' ? std::strtol(argv[1], &rest, 10) : -1;
  if (listen < 0 || listen > 65535 || *rest != 0) {
    std::fputs("usage: light_gateway LISTEN_PORT SERIAL_PORT   (it listens on 127.0.0.1; 0 takes a free port)\n", stderr);
    return 2;
  }
  sigset_t stop;  // blocked before the first thread starts, so that only the sigwait below takes them
  sigemptyset(&stop);
  sigaddset(&stop, SIGINT);
  sigaddset(&stop, SIGTERM);
  pthread_sigmask(SIG_BLOCK, &stop, nullptr);

  DeviceLink device(argv[2]);
  Gateway service(device);
  grpc::reflection::InitProtoReflectionServerBuilderPlugin();
  grpc::ServerBuilder builder;
  int port = 0;
  builder.AddChannelArgument(GRPC_ARG_ALLOW_REUSEPORT, 0);  // a second gateway on the same port must fail, not take half of the calls
  builder.AddListeningPort("127.0.0.1:" + std::to_string(listen), grpc::InsecureServerCredentials(), &port);
  builder.RegisterService(&service);
  const std::unique_ptr<grpc::Server> server = builder.BuildAndStart();
  if (!server || port == 0) {
    std::fprintf(stderr, "light_gateway: cannot listen on 127.0.0.1:%ld\n", listen);
    return 1;
  }
  std::printf("listening on 127.0.0.1:%d\n", port);
  std::fflush(stdout);
  int signal = 0;
  sigwait(&stop, &signal);
  server->Shutdown(std::chrono::system_clock::now() + std::chrono::seconds(1));
  return 0;
}
