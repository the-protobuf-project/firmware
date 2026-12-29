// service.hpp: the service tpp.updates.v1.Updates on a C++ link that other services use too, over the update core of runtime-cpp (tpp/updates/core.h). runtime-cpp has
// this glue only for a link in C that the glue owns (updates/service); this is the same behaviour, call by call, for the link of a generated application.
#ifndef OTA_UPDATE_SERVICE_HPP_
#define OTA_UPDATE_SERVICE_HPP_

#include <cstdint>
#include <optional>

#include "link/drivers/conn/conn.hpp"
#include "messages.hpp"
#include "tpp/updates/core.h"

namespace ota {

/// The update service of a device. It decides nothing: every call goes to the core, and the core's answer goes back.
class Service {
 public:
  /// Takes the calls of Updates on conn and answers them with core, which has started. Ok, or why the link refused.
  tpp::link::Status bind(tpp::link::Connection conn, tpp_updates* core);
  /// After each step of the core: gives credit for what was written, ends an upload whose last byte was written, and tells changes of state. True when it did something.
  bool turn(std::uint64_t now);
  /// True once after a call that may have given the core something to do.
  bool touched() const;
  /// True while a change of state still has to be told.
  bool owes_event() const { return owes_event_; }

 private:
  using Item = tpp::updates::v1::UploadImageRequest;                                       ///< A chunk.
  using UploadReply = tpp::link::Reply<tpp::updates::v1::UploadImageResponse>;             ///< The right to answer an upload.
  using Replay = tpp::link::StreamReply<tpp::updates::v1::ReplayUpdateAttemptsResponse>;   ///< The right to answer a replay.

  /// The status of the core.
  tpp_updates_status status() const;
  /// True when the core knows the attempt, now or in its history.
  bool known(std::uint32_t attempt) const;
  /// The answer for a result of the core that named attempt (0: none).
  tpp::link::Rpc code_of(std::int32_t rc, std::uint32_t attempt) const;
  /// Serves the six calls with one answer (calls.cpp).
  tpp::link::Status serve_calls();
  /// Serves UploadImage (upload.cpp).
  tpp::link::Status serve_upload();
  /// Serves ReplayUpdateAttempts (replay.cpp).
  tpp::link::Status serve_replay();
  /// One chunk. Ok when it was taken or the call was answered.
  tpp::link::Status item(tpp::link::Incoming<Item>& in, const UploadReply& reply);
  /// The first chunk of a call names the attempt. False when the call was answered.
  bool open_upload(std::uint32_t attempt, const UploadReply& reply);
  /// Answers an upload with an error and forgets it.
  void refuse_upload(const UploadReply& reply, tpp::link::Rpc code);
  /// Gives credit for the chunks that were written, and answers the end of the stream.
  bool upload_turn(std::uint64_t now);
  /// Sends attempts of the history until there is no room.
  void replay_more();
  /// Tells a change of state, and at most once a second how far the device is.
  void publish(std::uint64_t now);

  tpp::link::Connection conn_;                                  ///< The link.
  std::optional<tpp::updates::v1::link::Updates> service_;       ///< The generated service on it.
  tpp_updates* core_ = nullptr;                                 ///< The core.
  std::uint32_t staging_ = 0;                                   ///< The chunks that the core can hold.
  mutable bool touched_ = false;                                ///< See touched().
  bool owes_event_ = false;                   ///< See owes_event().
  std::uint32_t up_call_ = 0, up_attempt_ = 0, up_next_ = 0;    ///< The open upload: its call, its attempt, the offset it is at.
  std::uint32_t inflight_ = 0;                                  ///< Its chunks that wait to be written.
  bool up_end_ = false;                                         ///< Its last chunk came; the answer waits for the last write.
  UploadReply up_reply_{nullptr, 0};                            ///< The right to answer it.
  bool rp_active_ = false;                                      ///< A replay runs.
  std::uint32_t rp_at_ = 0, rp_end_ = 0;                        ///< The next attempt to send and the one after the last.
  Replay rp_reply_{nullptr, 0};                                 ///< The right to answer it.
  std::uint32_t told_state_ = 0, told_reason_ = 0, told_offset_ = 0;  ///< What was told last.
  std::uint64_t told_at_ = 0;                                   ///< When progress was told last.
};

/// Copies a version into its message.
void ToMessage(tpp_updates_v1_Version& out, const tpp_updates_version& v);
/// Copies a record of the history into its message.
void ToMessage(tpp_updates_v1_AttemptStatus& out, const tpp_updates_record& r);
/// The latest attempt of a status, as a record.
tpp_updates_record RecordOf(const tpp_updates_status& st);

}  // namespace ota

#endif  // OTA_UPDATE_SERVICE_HPP_
