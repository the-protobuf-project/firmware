// WRITTEN BY HAND in this sketch: the c_include header of acme/other/v1/other.pb.h (see general.codec.hpp).
#ifndef TPP_PREFIX_OTHER_CODEC_HPP_
#define TPP_PREFIX_OTHER_CODEC_HPP_

#include "nanopb_codec.hpp"
#include "acme/other/v1/other.pb.h"

namespace acme::other::v1 {
using CalibrateRequest = ::acme_other_v1_CalibrateRequest;
using CalibrateResponse = ::acme_other_v1_CalibrateResponse;
}  // namespace acme::other::v1

template <>
struct tpp::link::CodecFor<acme::other::v1::CalibrateRequest> : tpp_prefix::NanopbCodec<acme_other_v1_CalibrateRequest, &acme_other_v1_CalibrateRequest_msg> {};
template <>
struct tpp::link::CodecFor<acme::other::v1::CalibrateResponse> : tpp_prefix::NanopbCodec<acme_other_v1_CalibrateResponse, &acme_other_v1_CalibrateResponse_msg> {};

#endif  // TPP_PREFIX_OTHER_CODEC_HPP_
