// link_key.hpp: the key of light_ctl for a device with encryption: "--key-file PATH [--key-id N]" anywhere on the command line. PATH holds 64 hex digits, as "fw key new"
// writes them. The key is never printed and never on the command line, where other programs of the computer could read it.
#ifndef BUILDLIGHT_HOST_LINK_KEY_HPP_
#define BUILDLIGHT_HOST_LINK_KEY_HPP_

#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>

#include "link/drivers/serial/serial.hpp"
#if TPP_LINK_SECURITY
#include "tpp/firmware/encryption.hpp"
#endif

namespace light_ctl {

/// What the command line says about a key.
struct Key {
  bool given = false;           ///< There is a --key-file.
  const char* wrong = nullptr;  ///< Why it cannot be used, or null.
  std::uint32_t id = 1;         ///< The number of the key: "key_id" of the device's firmware file.
  std::uint8_t bytes[32]{};     ///< The key.
};

/// Reads 64 hex digits, and nothing else but the end of the line, from the file at path. Null, or what is wrong.
inline const char* ReadKey(const char* path, std::uint8_t (&bytes)[32]) {
  std::FILE* file = std::fopen(path, "r");
  if (file == nullptr) return "cannot read the key file";
  char text[67]{};
  std::size_t n = std::fread(text, 1, sizeof text - 1, file);
  std::fclose(file);
  while (n > 64 && (text[n - 1] == '\n' || text[n - 1] == '\r')) text[--n] = 0;
  if (n != 64 || std::strspn(text, "0123456789abcdefABCDEF") != 64) return "the key file must hold 64 hex digits";
  for (int i = 0; i < 32; ++i) {
    const char pair[3] = {text[2 * i], text[2 * i + 1], 0};
    bytes[i] = static_cast<std::uint8_t>(std::strtoul(pair, nullptr, 16));
  }
  return nullptr;
}

/// Takes the two options out of the command line, so that the rest of the program never sees them.
inline Key TakeKey(int& argc, char** argv) {
  Key key;
  int kept = 0;
  for (int i = 0; i < argc; ++i) {
    const bool is_file = std::strcmp(argv[i], "--key-file") == 0, is_id = std::strcmp(argv[i], "--key-id") == 0;
    if (!is_file && !is_id) {
      argv[kept++] = argv[i];
    } else if (++i == argc) {
      key.wrong = "--key-file and --key-id need a value";
    } else if (is_file) {
      key.given = true;
      key.wrong = ReadKey(argv[i], key.bytes);
    } else {
      char* rest = nullptr;
      const unsigned long id = std::strtoul(argv[i], &rest, 10);
      if (argv[i][0] < '0' || argv[i][0] > '9' || *rest != 0 || id > 255) key.wrong = "--key-id takes a number from 0 to 255";
      key.id = static_cast<std::uint32_t>(id);
    }
  }
  argc = kept;
#if !TPP_LINK_SECURITY
  if (key.given) key.wrong = "this light_ctl was built without encryption: build it with -DLIGHT_ENCRYPTION=ON";
#endif
  return key;
}

/// Opens the port with a plain link, or with one that the key protects. Never a plain one when a key is given.
template <tpp::link::Limits kPlain>
tpp::link::Result<tpp::link::Connection> Open(const char* port, tpp::link::Config settings, const Key& key, int& os_error) {
  const tpp::link::serial::Options options{.os_error = &os_error};
#if TPP_LINK_SECURITY
  if (key.given) {
    static constexpr tpp::link::Limits kSecure = [] {
      tpp::link::Limits l = kPlain;
      l.secure = true;
      return l;
    }();
    static tpp::link::Storage<kSecure> store;
    static tpp::fw::LinkKey link_key;
    link_key = {.id = key.id, .bytes = key.bytes};
    settings.security = tpp::fw::Encrypted(link_key);
    return tpp::link::serial::Connect(store, port, settings, options);
  }
#endif
  if (key.given) return tpp::link::Status(tpp::link::Status::Unsupported);
  static tpp::link::Storage<kPlain> store;
  return tpp::link::serial::Connect(store, port, settings, options);
}

/// What a link that will not open says about the key, or null when the event is about something else.
inline const char* WhyClosed(const tpp::link::Event& e) {
  if (e.code == tpp::link::Ev::SecurityRefused) return "the device and this program do not have the same key and key number: no session";
  if (e.code == tpp::link::Ev::SecurityDiffers) return "a key was given and the device has no encryption: no session";
  return nullptr;
}

}  // namespace light_ctl

#endif  // BUILDLIGHT_HOST_LINK_KEY_HPP_
