// WRITTEN BY HAND in this sketch: the file that Link's generated header includes in place of tpp/general/v1/general.pb.h (the c_include parameter of protoc-gen-link).
// It gives the header the proto-namespace type names it expects, and the CodecFor<T> that Link does not generate.
#ifndef TPP_PREFIX_GENERAL_NEWER_CODEC_HPP_
#define TPP_PREFIX_GENERAL_NEWER_CODEC_HPP_

#include "nanopb_codec.hpp"
#include "tpp/general/v1/general.pb.h"  // REAL nanopb output (gen/nanopb_newer, own C prefix; the newer proto), plain C structs named tpp_general_newv1_*

namespace tpp::general::v1 {
using Reboot = ::tpp_general_newv1_Reboot;
using SetLogLevel = ::tpp_general_newv1_SetLogLevel;
using Identify = ::tpp_general_newv1_Identify;
using ExecuteCommandRequest = ::tpp_general_newv1_ExecuteCommandRequest;
using ExecuteCommandResponse = ::tpp_general_newv1_ExecuteCommandResponse;
using Started = ::tpp_general_newv1_Started;
using BatteryLow = ::tpp_general_newv1_BatteryLow;
using DeviceEventRequest = ::tpp_general_newv1_DeviceEventRequest;
using DeviceEventResponse = ::tpp_general_newv1_DeviceEventResponse;
}  // namespace tpp::general::v1

template <>
struct tpp::link::CodecFor<tpp::general::v1::ExecuteCommandRequest> : tpp_prefix::NanopbCodec<tpp_general_newv1_ExecuteCommandRequest, &tpp_general_newv1_ExecuteCommandRequest_msg> {};
template <>
struct tpp::link::CodecFor<tpp::general::v1::ExecuteCommandResponse> : tpp_prefix::NanopbCodec<tpp_general_newv1_ExecuteCommandResponse, &tpp_general_newv1_ExecuteCommandResponse_msg> {};
template <>
struct tpp::link::CodecFor<tpp::general::v1::DeviceEventRequest> : tpp_prefix::NanopbCodec<tpp_general_newv1_DeviceEventRequest, &tpp_general_newv1_DeviceEventRequest_msg> {};
template <>
struct tpp::link::CodecFor<tpp::general::v1::DeviceEventResponse> : tpp_prefix::NanopbCodec<tpp_general_newv1_DeviceEventResponse, &tpp_general_newv1_DeviceEventResponse_msg> {};

#endif  // TPP_PREFIX_GENERAL_NEWER_CODEC_HPP_
