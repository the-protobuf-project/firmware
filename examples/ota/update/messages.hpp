// messages.hpp: the messages of tpp.updates.v1 under the names that Link's generated service expects, with their codecs. nanopb wrote the messages (gen/nanopb).
#ifndef OTA_UPDATE_MESSAGES_HPP_
#define OTA_UPDATE_MESSAGES_HPP_

#include "tpp/link/nanopb.hpp"
#include "tpp/updates/v1/calls.pb.h"
#include "tpp/updates/v1/transfer.pb.h"

namespace tpp::updates::v1 {
using InspectUpdateStatusRequest = ::tpp_updates_v1_InspectUpdateStatusRequest;      ///< The request to read the status.
using InspectUpdateStatusResponse = ::tpp_updates_v1_InspectUpdateStatusResponse;    ///< The facts of the device and its latest attempt.
using OfferUpdateRequest = ::tpp_updates_v1_OfferUpdateRequest;                      ///< A signed manifest.
using OfferUpdateResponse = ::tpp_updates_v1_OfferUpdateResponse;                    ///< What the device decided about it.
using UploadImageRequest = ::tpp_updates_v1_UploadImageRequest;                      ///< One chunk of the image.
using UploadImageResponse = ::tpp_updates_v1_UploadImageResponse;                    ///< How far the device got.
using ApplyUpdateRequest = ::tpp_updates_v1_ApplyUpdateRequest;                      ///< Asks for the switch.
using ApplyUpdateResponse = ::tpp_updates_v1_ApplyUpdateResponse;                    ///< The answer to it.
using ConfirmUpdateRequest = ::tpp_updates_v1_ConfirmUpdateRequest;                  ///< Keeps the program that is on trial.
using ConfirmUpdateResponse = ::tpp_updates_v1_ConfirmUpdateResponse;                ///< The state after it.
using RevertUpdateRequest = ::tpp_updates_v1_RevertUpdateRequest;                    ///< Gives the trial up.
using RevertUpdateResponse = ::tpp_updates_v1_RevertUpdateResponse;                  ///< The state after it.
using CancelUpdateRequest = ::tpp_updates_v1_CancelUpdateRequest;                    ///< Ends an attempt before the switch.
using CancelUpdateResponse = ::tpp_updates_v1_CancelUpdateResponse;                  ///< The state after it.
using ReplayUpdateAttemptsRequest = ::tpp_updates_v1_ReplayUpdateAttemptsRequest;    ///< Asks for the history.
using ReplayUpdateAttemptsResponse = ::tpp_updates_v1_ReplayUpdateAttemptsResponse;  ///< One attempt of it.
using PublishUpdateProgressRequest = ::tpp_updates_v1_PublishUpdateProgressRequest;  ///< The topic that tells how far the device is.
using PublishUpdateEventRequest = ::tpp_updates_v1_PublishUpdateEventRequest;        ///< The topic that tells a change of state.
}  // namespace tpp::updates::v1

#include "tpp/updates/v1/Updates.service.hpp"  // Link's output; its bounds are used below

/// The codec of one message: NAME, with the bound that Link computed.
#define OTA_CODEC(NAME) TPP_LINK_NANOPB_CODEC_FOR(tpp::updates::v1::NAME, tpp_updates_v1_##NAME, tpp::updates::v1::link::k##NAME##MaxSize)
OTA_CODEC(InspectUpdateStatusRequest);
OTA_CODEC(InspectUpdateStatusResponse);
OTA_CODEC(OfferUpdateRequest);
OTA_CODEC(OfferUpdateResponse);
OTA_CODEC(UploadImageRequest);
OTA_CODEC(UploadImageResponse);
OTA_CODEC(ApplyUpdateRequest);
OTA_CODEC(ApplyUpdateResponse);
OTA_CODEC(ConfirmUpdateRequest);
OTA_CODEC(ConfirmUpdateResponse);
OTA_CODEC(RevertUpdateRequest);
OTA_CODEC(RevertUpdateResponse);
OTA_CODEC(CancelUpdateRequest);
OTA_CODEC(CancelUpdateResponse);
OTA_CODEC(ReplayUpdateAttemptsRequest);
OTA_CODEC(ReplayUpdateAttemptsResponse);
OTA_CODEC(PublishUpdateProgressRequest);
OTA_CODEC(PublishUpdateEventRequest);
#undef OTA_CODEC

#endif  // OTA_UPDATE_MESSAGES_HPP_
