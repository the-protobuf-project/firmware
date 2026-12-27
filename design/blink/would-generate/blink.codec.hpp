// WRITTEN BY HAND in this sketch. A later generator would write it from blink.proto (and the nanopb output); it is the file that Link's generated header includes
// in place of foo/bar.pb.h (the c_include parameter of protoc-gen-link). It gives the header the proto-namespace type names it expects, and the CodecFor<T> that Link does not generate.
#ifndef BLINK_V1_CODEC_HPP_
#define BLINK_V1_CODEC_HPP_

#include <cstddef>
#include <cstdint>
#include <span>

#include <tpp/link.hpp>

#include <pb_decode.h>  // nanopb's own runtime
#include <pb_encode.h>

#include "blink/v1/blink.pb.h"  // REAL nanopb output (gen/nanopb), plain C structs named blink_v1_*

namespace blink::v1 {
using Led = ::blink_v1_Led;                          ///< The message Led, as nanopb made it.
using GetLedRequest = ::blink_v1_GetLedRequest;      ///< The message GetLedRequest, as nanopb made it.
using SwitchLedRequest = ::blink_v1_SwitchLedRequest;  ///< The message SwitchLedRequest, as nanopb made it.
}  // namespace blink::v1

namespace blink::v1::wire {

/// The codec of one nanopb message: T is its struct and Fields its descriptor. Encodes into the caller's buffer, decodes without heap.
template <class T, const pb_msgdesc_t* Fields>
struct NanopbCodec {
  /// Encodes v into out; BufferTooSmall when it does not fit (the link then answers TooLarge).
  static tpp::link::Result<std::size_t> encode(const T& v, std::span<std::byte> out) {
    pb_ostream_t s = pb_ostream_from_buffer(reinterpret_cast<pb_byte_t*>(out.data()), out.size());
    if (!pb_encode(&s, Fields, &v)) return tpp::link::Status::BufferTooSmall;
    return s.bytes_written;
  }
  /// Decodes a T from in; InvalidArgument for bytes that do not parse (or a string longer than the options file allows).
  static tpp::link::Result<T> decode(std::span<const std::byte> in) {
    T v{};
    pb_istream_t s = pb_istream_from_buffer(reinterpret_cast<const pb_byte_t*>(in.data()), in.size());
    if (!pb_decode(&s, Fields, &v)) return tpp::link::Status::InvalidArgument;
    return v;
  }
};

}  // namespace blink::v1::wire

/// The codec of Led.
template <>
struct tpp::link::CodecFor<blink::v1::Led> : blink::v1::wire::NanopbCodec<blink_v1_Led, &blink_v1_Led_msg> {};
/// The codec of GetLedRequest.
template <>
struct tpp::link::CodecFor<blink::v1::GetLedRequest> : blink::v1::wire::NanopbCodec<blink_v1_GetLedRequest, &blink_v1_GetLedRequest_msg> {};
/// The codec of SwitchLedRequest.
template <>
struct tpp::link::CodecFor<blink::v1::SwitchLedRequest> : blink::v1::wire::NanopbCodec<blink_v1_SwitchLedRequest, &blink_v1_SwitchLedRequest_msg> {};

#endif  // BLINK_V1_CODEC_HPP_
