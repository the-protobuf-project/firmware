// WRITTEN BY HAND in this sketch. A later generator would write one line for each message that the services name. The codecs are Link's own nanopb adapter
// (runtime-cpp link/adapters/nanopb): the macro makes CodecFor<T> over pb_encode and pb_decode and checks at compile time that nanopb's struct can hold the largest
// message that the proto allows (TYPE_size >= the bound that Link computed). The bounds come from Link's generated service headers, so those come first.
// The messages are the same on the device and on the host, so the lines exist once; they take the bounds from the device's headers (the host's are equal: test/parking_test.cpp checks it).
#ifndef PARKING_V1_CODECS_HPP_
#define PARKING_V1_CODECS_HPP_

#include "parking/v1/Parking.service.hpp"        // Link's output, role=device (gen/device)
#include "tpp/firmware/v1/Device.service.hpp"    // Link's output, role=device
#include "tpp/link/nanopb.hpp"                   // the adapter: nanopb.h, nanopb's pb.h

namespace link_std = tpp::firmware::v1::link;  ///< Link's names for the standard service.
namespace link_product = parking::v1::link;    ///< Link's names for the product service.

TPP_LINK_NANOPB_CODEC_FOR(tpp::firmware::v1::ExecuteCommandRequest, tpp_firmware_v1_ExecuteCommandRequest, link_std::kExecuteCommandRequestMaxSize);
TPP_LINK_NANOPB_CODEC_FOR(tpp::firmware::v1::ExecuteCommandResponse, tpp_firmware_v1_ExecuteCommandResponse, link_std::kExecuteCommandResponseMaxSize);
TPP_LINK_NANOPB_CODEC_FOR(tpp::firmware::v1::PublishEventRequest, tpp_firmware_v1_PublishEventRequest, link_std::kPublishEventRequestMaxSize);
TPP_LINK_NANOPB_CODEC_FOR(parking::v1::GetBayRequest, parking_v1_GetBayRequest, link_product::kGetBayRequestMaxSize);
TPP_LINK_NANOPB_CODEC_FOR(parking::v1::Bay, parking_v1_Bay, link_product::kBayMaxSize);
TPP_LINK_NANOPB_CODEC_FOR(parking::v1::ReportBayRequest, parking_v1_ReportBayRequest, link_product::kReportBayRequestMaxSize);

#endif  // PARKING_V1_CODECS_HPP_
