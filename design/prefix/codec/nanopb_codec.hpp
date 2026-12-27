// WRITTEN BY HAND in this sketch (the same shape as design/blink/would-generate/blink.codec.hpp): the codec of one nanopb message.
// A later generator would write the per-proto headers that use it. Encodes into the caller's buffer, decodes without heap.
#ifndef TPP_PREFIX_NANOPB_CODEC_HPP_
#define TPP_PREFIX_NANOPB_CODEC_HPP_

#include <cstddef>
#include <cstdint>
#include <span>

#include <tpp/link.hpp>

#include <pb_decode.h>  // nanopb's own runtime
#include <pb_encode.h>

namespace tpp_prefix {

/// The codec of one nanopb message: T is its struct and Fields its descriptor.
template <class T, const pb_msgdesc_t* Fields>
struct NanopbCodec {
  /// Encodes v into out; BufferTooSmall when it does not fit (the link then answers TooLarge).
  static tpp::link::Result<std::size_t> encode(const T& v, std::span<std::byte> out) {
    pb_ostream_t s = pb_ostream_from_buffer(reinterpret_cast<pb_byte_t*>(out.data()), out.size());
    if (!pb_encode(&s, Fields, &v)) return tpp::link::Status::BufferTooSmall;
    return s.bytes_written;
  }
  /// Decodes a T from in; InvalidArgument for bytes that do not parse. A field that T does not have (a newer oneof member) is skipped by nanopb.
  static tpp::link::Result<T> decode(std::span<const std::byte> in) {
    T v{};
    pb_istream_t s = pb_istream_from_buffer(reinterpret_cast<const pb_byte_t*>(in.data()), in.size());
    if (!pb_decode(&s, Fields, &v)) return tpp::link::Status::InvalidArgument;
    return v;
  }
};

}  // namespace tpp_prefix

#endif  // TPP_PREFIX_NANOPB_CODEC_HPP_
