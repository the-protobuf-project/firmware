// app.hpp: what every application base has in common, written once: the runner, and the optional member functions of the application that it calls only if they exist.
#ifndef TPP_FW_APP_HPP_
#define TPP_FW_APP_HPP_

#include "fw/runner.hpp"

namespace tpp::fw {

/// The base of a generated application base (BlinkApp, ...). App is the owner's class. It may have started(), link_up() and link_lost(); each is called if it exists.
template <class App>
class AppBase {
 public:
  /// The runner of this program, for alarms and posts; valid after bind_runner.
  Runner& runner() { return *runner_; }

 protected:
  /// Joins the application to the runner and to the Connection: started() runs from Runner::start, link_up() and link_lost() from the pump when the session opens and when it is lost.
  link::Status bind_runner(link::Connection conn, Runner& r) {
    runner_ = &r;
    r.attach(conn);
    App* app = static_cast<App*>(this);
    r.on_start(Hook<std::uint64_t>([app](std::uint64_t) {
      (void)app;
      if constexpr (requires(App& a) { a.started(); }) app->started();
    }));
    return conn->on_event([app](const link::Event& e) {
      (void)app;
      if (e.code == link::Ev::Open) {
        if constexpr (requires(App& a) { a.link_up(); }) app->link_up();
      } else if (e.code == link::Ev::Lost) {
        if constexpr (requires(App& a) { a.link_lost(); }) app->link_lost();
      }
    });
  }

 private:
  Runner* runner_ = nullptr;  ///< Set by bind_runner.
};

}  // namespace tpp::fw

#endif  // TPP_FW_APP_HPP_
