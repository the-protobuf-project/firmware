// program.hpp: the three versions of the sample. The build picks one by its number (OTA_PROGRAM, 1 to 3); a test can run all three in one program.
#ifndef OTALIGHT_PROGRAM_HPP_
#define OTALIGHT_PROGRAM_HPP_

#include "otalight.app.hpp"

#ifndef OTA_PROGRAM
#define OTA_PROGRAM 1  ///< Which version this build is.
#endif

/// What differs from one version to the next.
struct Program {
  char version[8];                ///< Its version. The build gives the image the same one.
  otalight_v1_Light_Color color;  ///< The colour, for the host.
  tpp::fw::Colour low, high;      ///< The darkest and the brightest light of a breath.
  bool works;                     ///< False: it never says that it works, so nobody can confirm it.
};

/// Version 1 is blue, version 2 is green, and version 3 is broken on purpose.
inline constexpr Program kPrograms[] = {
    {"1.0.0", otalight_v1_Light_Color_BLUE, {0, 0, 20}, {0, 0, 90}, true},
    {"2.0.0", otalight_v1_Light_Color_GREEN, {0, 6, 0}, {0, 40, 0}, true},
    {"3.0.0", otalight_v1_Light_Color_RED, {10, 0, 0}, {60, 0, 0}, false},
};
static_assert(OTA_PROGRAM >= 1 && OTA_PROGRAM <= 3, "OTA_PROGRAM is 1, 2 or 3");

#endif  // OTALIGHT_PROGRAM_HPP_
