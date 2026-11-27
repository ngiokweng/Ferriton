cmake_minimum_required(VERSION 3.20)
project(ferriton_solver_probe LANGUAGES CXX)
add_executable(solver_probe probe.cpp)
target_compile_features(solver_probe PRIVATE cxx_std_17)
target_include_directories(solver_probe PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${CAPSTONE_INCLUDE}" "${Z3_INCLUDE}" "${BITWUZLA_INCLUDE}")
target_link_libraries(solver_probe PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
add_executable(resource_probe resources.cpp)
target_compile_features(resource_probe PRIVATE cxx_std_17)
target_include_directories(resource_probe PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${CAPSTONE_INCLUDE}" "${Z3_INCLUDE}" "${BITWUZLA_INCLUDE}")
target_link_libraries(resource_probe PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
