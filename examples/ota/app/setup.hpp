// setup.hpp: what the board and the tests share: the sizes of the link with both services, and who this device is.
#ifndef OTALIGHT_SETUP_HPP_
#define OTALIGHT_SETUP_HPP_

#include "app.hpp"
#include "device.hpp"

namespace otalight {

/// The link of the device. gen/firmware sizes a link for the application's service alone; this one has room for the updates too: their messages, their stream, their calls.
inline constexpr tpp::link::Limits kLinkLimits{.max_packet = 244, .mtu = 244, .channels = otalight_table::kChannelsNeeded, .max_message = otalight_table::kMaxMessage,
                                               .rx_slots = 3, .tx_slots = 3, .max_calls = 4, .handlers = otalight_table::kHandlersNeeded, .stream = true,
                                               .stream_window = ota::kWindow, .parked = 3};
static_assert(otalight_table::Fits(kLinkLimits), "the limits must fit both services");

/// The memory of that link: no heap.
using LinkStore = tpp::link::Storage<kLinkLimits>;

/// Who this device is. A release for another product, or for another revision of the board, is refused.
inline constexpr ota::Identity kIdentity{.product = {'o', 't', 'a', 'l', 'i', 'g', 'h', 't', '-', 'e', 's', 'p', '3', '2', 's', '3'}, .hw_rev = 0, .trial_timeout_ms = 60000};

/// The question of the update service to the application.
inline bool Works(void* app) { return static_cast<App*>(app)->works(); }

}  // namespace otalight

#endif  // OTALIGHT_SETUP_HPP_
