// CodecFor<T> for every nanopb message, written once. The same for all forms.
// Link's generated code asks for CodecFor<T>; nanopb's C++ descriptors (--cpp-descriptors) name the fields.
#pragma once
#include <pb_decode.h>
#include <pb_encode.h>

#include <tpp/link.hpp>

template <class T>
concept NbMessage = requires { nanopb::MessageDescriptor<T>::fields(); };

template <NbMessage T>
struct tpp::link::CodecFor<T> {
  static Result<std::size_t> encode(const T& v, std::span<std::byte> out) {
    pb_ostream_t s = pb_ostream_from_buffer(reinterpret_cast<pb_byte_t*>(out.data()), out.size());
    if (!pb_encode(&s, nanopb::MessageDescriptor<T>::fields(), &v)) return Status::BufferTooSmall;
    return s.bytes_written;
  }
  static Result<T> decode(std::span<const std::byte> in) {
    T v{};
    pb_istream_t s = pb_istream_from_buffer(reinterpret_cast<const pb_byte_t*>(in.data()), in.size());
    if (!pb_decode(&s, nanopb::MessageDescriptor<T>::fields(), &v)) return Status::InvalidArgument;
    return v;
  }
};
