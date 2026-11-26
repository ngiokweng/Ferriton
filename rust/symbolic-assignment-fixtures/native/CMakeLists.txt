cmake_minimum_required(VERSION 3.20)
project(ferriton_symbolic_assignment_oracle LANGUAGES CXX)
find_package(Python3 COMPONENTS Interpreter Development.Module REQUIRED)
Python3_add_library(_symbolic_assignment_oracle MODULE observe.cpp)
target_compile_features(_symbolic_assignment_oracle PRIVATE cxx_std_17)
target_include_directories(_symbolic_assignment_oracle PRIVATE
    "${TRITON_SOURCE}/src/libtriton/includes"
    "${TRITON_BUILD}/src/libtriton/includes"
    "${TRITON_CAPSTONE_INCLUDE}")
target_link_libraries(_symbolic_assignment_oracle PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
add_custom_command(TARGET _symbolic_assignment_oracle POST_BUILD COMMAND ${CMAKE_COMMAND} -E copy_if_different
    "${TRITON_BUILD}/src/libtriton/Release/triton.dll" "$<TARGET_FILE_DIR:_symbolic_assignment_oracle>/triton.dll")
