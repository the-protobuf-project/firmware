// WRITTEN BY HAND in this sketch. A later protoc-gen-firmware would write it from the two protos. It is the header that Link's generated service headers include in place of
// foo/bar.pb.h (the c_include parameter, see generate.sh): it gives them the names they expect, in the proto namespaces, for the C structs that nanopb wrote.
// The sketch names only the messages that the code uses (15 of the 56 of the two protos); a generator would name all of them, and the enum values too.
#ifndef PARKING_V1_TYPES_HPP_
#define PARKING_V1_TYPES_HPP_

#include "google/rpc/code.pb.h"      // REAL nanopb output (gen/nanopb), plain C structs named package_Message
#include "parking/v1/parking.pb.h"
#include "tpp/firmware/v1/device.pb.h"
#include "tpp/firmware/v1/info.pb.h"
#include "tpp/firmware/v1/settings.pb.h"
#include "tpp/firmware/v1/types.pb.h"

namespace tpp::firmware::v1 {
using ExecuteCommandRequest = ::tpp_firmware_v1_ExecuteCommandRequest;    ///< The message ExecuteCommandRequest, as nanopb made it.
using ExecuteCommandResponse = ::tpp_firmware_v1_ExecuteCommandResponse;  ///< The message ExecuteCommandResponse.
using PublishEventRequest = ::tpp_firmware_v1_PublishEventRequest;        ///< The message PublishEventRequest.
using PublishEventResponse = ::tpp_firmware_v1_PublishEventResponse;      ///< The message PublishEventResponse.
using SettingReadCommand = ::tpp_firmware_v1_SettingReadCommand;          ///< The message SettingReadCommand.
using SettingReadReply = ::tpp_firmware_v1_SettingReadReply;              ///< The message SettingReadReply.
using SettingWriteCommand = ::tpp_firmware_v1_SettingWriteCommand;        ///< The message SettingWriteCommand.
using SettingWriteReply = ::tpp_firmware_v1_SettingWriteReply;            ///< The message SettingWriteReply.
using UnknownReply = ::tpp_firmware_v1_UnknownReply;                      ///< The message UnknownReply.
}  // namespace tpp::firmware::v1

namespace parking::v1 {
using Bay = ::parking_v1_Bay;                          ///< The message Bay.
using BayLevel = ::parking_v1_BayLevel;                ///< The message BayLevel.
using GetBayRequest = ::parking_v1_GetBayRequest;      ///< The message GetBayRequest.
using ReportBayRequest = ::parking_v1_ReportBayRequest;  ///< The message ReportBayRequest.
using ReportBayResponse = ::parking_v1_ReportBayResponse;  ///< The message ReportBayResponse.
using Settings = ::parking_v1_Settings;                ///< The message Settings.
using State = ::parking_v1_BayLevel_State;             ///< The enum BayLevel.State.
using Reason = ::parking_v1_ReportBayRequest_Reason;   ///< The enum ReportBayRequest.Reason.

inline constexpr auto kStateUnknown = parking_v1_BayLevel_State_STATE_UNKNOWN;     ///< BayLevel.State.STATE_UNKNOWN.
inline constexpr auto kStateFree = parking_v1_BayLevel_State_STATE_FREE;           ///< BayLevel.State.STATE_FREE.
inline constexpr auto kStateOccupied = parking_v1_BayLevel_State_STATE_OCCUPIED;   ///< BayLevel.State.STATE_OCCUPIED.
inline constexpr auto kReasonChange = parking_v1_ReportBayRequest_Reason_REASON_CHANGE;        ///< ReportBayRequest.Reason.REASON_CHANGE.
inline constexpr auto kReasonHeartbeat = parking_v1_ReportBayRequest_Reason_REASON_HEARTBEAT;  ///< ReportBayRequest.Reason.REASON_HEARTBEAT.
inline constexpr auto kReasonStart = parking_v1_ReportBayRequest_Reason_REASON_START;          ///< ReportBayRequest.Reason.REASON_START.
inline constexpr auto kReasonNone = parking_v1_ReportBayRequest_Reason_REASON_UNSPECIFIED;     ///< "no report waits" (the value 0, never sent).
}  // namespace parking::v1

#endif  // PARKING_V1_TYPES_HPP_
