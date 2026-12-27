// WRITTEN BY HAND in this sketch: the c_include header of acme/parking/v1/parking.pb.h (see general.codec.hpp).
#ifndef TPP_PREFIX_PARKING_CODEC_HPP_
#define TPP_PREFIX_PARKING_CODEC_HPP_

#include "nanopb_codec.hpp"
#include "acme/parking/v1/parking.pb.h"

namespace acme::parking::v1 {
using GetDistanceRequest = ::acme_parking_v1_GetDistanceRequest;
using GetDistanceResponse = ::acme_parking_v1_GetDistanceResponse;
using SetThresholdRequest = ::acme_parking_v1_SetThresholdRequest;
using SetThresholdResponse = ::acme_parking_v1_SetThresholdResponse;
}  // namespace acme::parking::v1

template <>
struct tpp::link::CodecFor<acme::parking::v1::GetDistanceRequest> : tpp_prefix::NanopbCodec<acme_parking_v1_GetDistanceRequest, &acme_parking_v1_GetDistanceRequest_msg> {};
template <>
struct tpp::link::CodecFor<acme::parking::v1::GetDistanceResponse> : tpp_prefix::NanopbCodec<acme_parking_v1_GetDistanceResponse, &acme_parking_v1_GetDistanceResponse_msg> {};
template <>
struct tpp::link::CodecFor<acme::parking::v1::SetThresholdRequest> : tpp_prefix::NanopbCodec<acme_parking_v1_SetThresholdRequest, &acme_parking_v1_SetThresholdRequest_msg> {};
template <>
struct tpp::link::CodecFor<acme::parking::v1::SetThresholdResponse> : tpp_prefix::NanopbCodec<acme_parking_v1_SetThresholdResponse, &acme_parking_v1_SetThresholdResponse_msg> {};

#endif  // TPP_PREFIX_PARKING_CODEC_HPP_
