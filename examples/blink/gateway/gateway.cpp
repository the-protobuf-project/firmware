// blink_gateway: the bridge between a backend and the device. It serves the service Blink of blink.proto over gRPC, and answers each call by making the same call
// to the device over Link. "blink_gateway LISTEN TARGET", for example: blink_gateway 127.0.0.1:50051 serial:/dev/NAME
//
// DEVELOPMENT ONLY: the gRPC side has no TLS and no sign-in, and Link has no encryption yet. Listen on 127.0.0.1, or put it behind something that has both.
#include <grpcpp/ext/proto_server_reflection_plugin.h>
#include <grpcpp/grpcpp.h>

#include <cstdio>
#include <memory>
#include <string>

#include "blink/v1/blink.grpc.pb.h"
#include "device_link.hpp"

namespace {

/// Turns the device's answer into gRPC's: the codes have the same names, so the backend sees the same reason as a program on the serial line would.
grpc::Status Reply(const DeviceAnswer& answer, blink::v1::Led* led) {
  if (answer.code == 0) {
    led->set_name("led");
    led->set_on(answer.on);
    return grpc::Status::OK;
  }
  if (answer.code == 14) return {grpc::StatusCode::UNAVAILABLE, "no session with the device"};
  if (answer.code == 4) return {grpc::StatusCode::DEADLINE_EXCEEDED, "the device did not answer in time"};
  const bool known = answer.code <= 16;
  return {known ? static_cast<grpc::StatusCode>(answer.code) : grpc::StatusCode::UNKNOWN, "the device refused or failed the call"};
}

/// The service of blink.proto, answered by the device.
class Gateway final : public blink::v1::Blink::Service {
 public:
  /// Serves the device behind device, which outlives this.
  explicit Gateway(DeviceLink& device) : device_(device) {}

  /// GetLed over gRPC becomes GetLed over Link.
  grpc::Status GetLed(grpc::ServerContext*, const blink::v1::GetLedRequest* request, blink::v1::Led* led) override {
    if (request->name() != "led") return {grpc::StatusCode::INVALID_ARGUMENT, "the name of the LED is \"led\""};
    return Reply(device_.GetLed(), led);
  }

  /// SwitchLed over gRPC becomes SwitchLed over Link.
  grpc::Status SwitchLed(grpc::ServerContext*, const blink::v1::SwitchLedRequest* request, blink::v1::Led* led) override {
    if (request->name() != "led") return {grpc::StatusCode::INVALID_ARGUMENT, "the name of the LED is \"led\""};
    return Reply(device_.SwitchLed(request->on()), led);
  }

 private:
  DeviceLink& device_;
};
}  // namespace

/// Opens the device, then serves until the program is killed. 2 for a wrong call; 1 when something cannot be opened.
int main(int argc, char** argv) {
  if (argc != 3) {
    std::fputs("usage: blink_gateway LISTEN_ADDRESS serial:PORT | udp:LOCAL_PORT:DEVICE_IP:DEVICE_PORT\n", stderr);
    return 2;
  }
  DeviceLink device;
  if (const std::string why = device.Open(argv[2]); !why.empty()) {
    std::fprintf(stderr, "blink_gateway: %s\n", why.c_str());
    return 1;
  }
  Gateway service(device);
  grpc::reflection::InitProtoReflectionServerBuilderPlugin();
  grpc::ServerBuilder builder;
  int port = 0;
  builder.AddListeningPort(argv[1], grpc::InsecureServerCredentials(), &port);
  builder.RegisterService(&service);
  const std::unique_ptr<grpc::Server> server = builder.BuildAndStart();
  if (!server || port == 0) {
    std::fprintf(stderr, "blink_gateway: cannot listen on %s\n", argv[1]);
    return 1;
  }
  std::printf("listening on port %d\n", port);
  std::fflush(stdout);
  server->Wait();
  return 0;
}
