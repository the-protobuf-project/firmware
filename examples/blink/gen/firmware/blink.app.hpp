// WRITTEN BY HAND for protoc-gen-firmware, which will write this file (it does not yet): the application base of Blink: tables and bindings only.
// The owner's class App derives from BlinkApp<App>. The base has the parts, the sizes of the link and the binding of each method of the service to the
// member function of App with the same name (a method that App lacks is not served: Link answers it "not implemented"). It decides nothing else.

#ifndef BLINK_APP_HPP_
#define BLINK_APP_HPP_

#include <cstring>

#include "blink.codec.hpp"
#include "blink.wiring.hpp"
#include "tpp/firmware.hpp"

namespace blink::v1 {

/// The sizes of the link of the device, from the numbers Link generated for the service Blink. The transport is a serial line (firmware.yaml): a byte stream.
/// The standard service is not served in this build, so the sizes are Blink's own, not the table's (blink_table::kMaxMessage is 240, the standard reply's).
inline constexpr tpp::link::Limits kLimits{.max_packet = 244, .mtu = 244, .channels = blink_table::kChannelsNeeded, .max_message = link::Blink::kMaxMessage,
                                           .rx_slots = 1, .tx_slots = 1, .max_calls = 2, .handlers = link::Blink::kHandlersNeeded, .stream = true,
                                           .stream_window = 0, .parked = 2};
static_assert(link::Blink::Fits(kLimits), "the limits must fit the service");

/// The memory of the link of the device: no heap.
using Store = tpp::link::Storage<kLimits>;

/// What Link needs to know about this side: the names, the schema digest and the protobuf codec of the payloads.
inline tpp::link::Config LinkConfig() {
  return tpp::link::Config{.names = blink_table::kNames, .schema_digest = blink_table::kSchemaDigest, .codecs = {tpp::link::Codec::Protobuf}};
}

/// The parts of Blink, as the wiring file wires them.
struct Parts {
  tpp::fw::Led led{::blink::kWiring[0], tpp::fw::Active::High};  ///< The LED: part "led", active high.
};

/// The base of the owner's App.
template <class App>
class BlinkApp : public tpp::fw::AppBase<App> {
 public:
  Parts parts;  ///< The parts, for the owner's methods.

  /// Joins the app to the link of conn and to the runner: the wiring, the service, each method the App has, the parts. Ok, or why not.
  tpp::link::Status bind(tpp::link::Connection conn, tpp::fw::Runner& runner) {
    tpp::link::Status st = runner.wire(::blink::kWiring);
    const link::Blink service = link::Blink::Use(conn, link::Blink::Codecs{});
    if (st && !service.status()) st = service.status();
    App* app = static_cast<App*>(this);
    if constexpr (requires(App& a, const GetLedRequest& q, Led& l) { a.GetLed(q, l); }) {
      if (st) st = service.GetLed().Serve([app](const GetLedRequest& q, tpp::link::Reply<Led> reply) -> tpp::link::Status {
        Led out = blink_v1_Led_init_zero;
        return app->answer(reply, out, [&](Led& l) {
          std::memcpy(l.name, "led", 4);  // the name of the singleton, filled in for the owner
          return IsLed(q.name) ? app->GetLed(q, l) : tpp::link::Rpc::InvalidArgument;
        });
      });
    }
    if constexpr (requires(App& a, const SwitchLedRequest& q, Led& l) { a.SwitchLed(q, l); }) {
      if (st) st = service.SwitchLed().Serve([app](const SwitchLedRequest& q, tpp::link::Reply<Led> reply) -> tpp::link::Status {
        Led out = blink_v1_Led_init_zero;
        return app->answer(reply, out, [&](Led& l) {
          std::memcpy(l.name, "led", 4);  // the name of the singleton, filled in for the owner
          return IsLed(q.name) ? app->SwitchLed(q, l) : tpp::link::Rpc::InvalidArgument;
        });
      });
    }
    if (st) st = runner.add(parts.led);
    return st ? this->bind_runner(conn, runner) : st;
  }

 private:
  /// True when name is the one name of the singleton: "led".
  static bool IsLed(const char* name) { return std::strcmp(name, "led") == 0; }
};

}  // namespace blink::v1

#endif  // BLINK_APP_HPP_
