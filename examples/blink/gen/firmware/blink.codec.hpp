// WRITTEN BY HAND for protoc-gen-firmware, which will write this file (it does not yet): the types of Blink as nanopb wrote them, under the names of the proto, and the codec of each message.
// The order matters: the aliases first (Link's service header names the types by them), then the service header, then the codec lines, which need its sizes.

#ifndef BLINK_CODEC_HPP_
#define BLINK_CODEC_HPP_

#include <cstdint>

#include "blink/v1/blink.pb.h"
#include "tpp/link/nanopb.hpp"

namespace blink::v1 {
using Led = ::blink_v1_Led;                            ///< The message Led, as nanopb made it.
using GetLedRequest = ::blink_v1_GetLedRequest;        ///< The message GetLedRequest, as nanopb made it.
using SwitchLedRequest = ::blink_v1_SwitchLedRequest;  ///< The message SwitchLedRequest, as nanopb made it.
}  // namespace blink::v1

#include "blink/v1/Blink.service.hpp"  // Link's output, role=device; its bounds are used below

/// The codec of Led.
TPP_LINK_NANOPB_CODEC_FOR(blink::v1::Led, blink_v1_Led, blink::v1::link::kLedMaxSize);
/// The codec of GetLedRequest.
TPP_LINK_NANOPB_CODEC_FOR(blink::v1::GetLedRequest, blink_v1_GetLedRequest, blink::v1::link::kGetLedRequestMaxSize);
/// The codec of SwitchLedRequest.
TPP_LINK_NANOPB_CODEC_FOR(blink::v1::SwitchLedRequest, blink_v1_SwitchLedRequest, blink::v1::link::kSwitchLedRequestMaxSize);

#endif  // BLINK_CODEC_HPP_
