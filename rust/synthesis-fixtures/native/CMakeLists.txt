cmake_minimum_required(VERSION 3.20)
project(ferriton_synthesis_probe LANGUAGES CXX)
add_executable(synthesis_probe probe.cpp)
# These native-only symbols are not exported by the Windows DLL. Compile the
# unchanged pinned module locally so table mutation reaches this exact engine.
target_sources(synthesis_probe PRIVATE
  "${TRITON_SOURCE}/src/libtriton/engines/synthesis/synthesizer.cpp"
  "${TRITON_SOURCE}/src/libtriton/engines/synthesis/synthesisResult.cpp"
  "${TRITON_SOURCE}/src/libtriton/engines/synthesis/oracleTable.cpp")
target_compile_features(synthesis_probe PRIVATE cxx_std_17)
target_include_directories(synthesis_probe PRIVATE
  "${TRITON_SOURCE}/src/libtriton/includes"
  "${TRITON_BUILD}/src/libtriton/includes"
  "${CAPSTONE_INCLUDE}" "${Z3_INCLUDE}" "${BITWUZLA_INCLUDE}")
target_link_libraries(synthesis_probe PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
