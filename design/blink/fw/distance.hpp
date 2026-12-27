// distance.hpp: the part that measures a distance. It answers with a Link Result, so it is kept out of parts.hpp, which knows only tpp/hw.h.
#ifndef TPP_FW_DISTANCE_HPP_
#define TPP_FW_DISTANCE_HPP_

#include <cstdint>

#include "fw/parts.hpp"
#include "tpp/link.hpp"

namespace tpp::fw {

/// A value or a Link status that says why there is none (Link's Result, under the name the application uses).
template <class T>
using Result = tpp::link::Result<T>;

/// A part that measures a distance in millimetres: an ultrasonic or time-of-flight sensor. The code for one chip implements it.
class Distance : public Part {
 public:
  /// Measures once; the distance in millimetres, or why there is none (Io, ...). Called from the application, never from an interrupt.
  virtual Result<std::uint32_t> read_mm() = 0;
};

}  // namespace tpp::fw

#endif  // TPP_FW_DISTANCE_HPP_
