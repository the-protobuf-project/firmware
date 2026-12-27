// app.hpp: the application of Bench. It is empty: the generated base answers the standard device service.
#ifndef BENCH_APP_APP_HPP_
#define BENCH_APP_APP_HPP_

#include "bench.app.hpp"

/// The owner's application, with nothing in it.
class App : public bench::BenchApp<App> {};

#endif  // BENCH_APP_APP_HPP_
