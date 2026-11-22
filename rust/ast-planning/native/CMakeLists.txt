cmake_minimum_required(VERSION 3.20)
project(ferriton_ast_design_probes LANGUAGES CXX)

foreach(required TRITON_SOURCE TRITON_BUILD TRITON_CAPSTONE_INCLUDE)
    if(NOT DEFINED ${required})
        message(FATAL_ERROR "Set ${required} to the pinned native oracle location.")
    endif()
endforeach()

# This oracle's Capstone enables ARM only. Reuse the original tests with exactly
# six architecture-fixture substitutions in a generated copy; never edit Triton.
file(READ "${TRITON_SOURCE}/src/testers/unittests/test_ast_lifetime.cpp" lifetime_source)
string(REPLACE "ARCH_X86_64" "ARCH_AARCH64" lifetime_arm_source "${lifetime_source}")
file(WRITE "${CMAKE_CURRENT_BINARY_DIR}/test_ast_lifetime_arm.cpp" "${lifetime_arm_source}")
add_executable(ast_lifetime "${CMAKE_CURRENT_BINARY_DIR}/test_ast_lifetime_arm.cpp")
add_executable(ast_graph_probe graph_probe.cpp)
foreach(target ast_lifetime ast_graph_probe)
    target_compile_features(${target} PRIVATE cxx_std_17)
    target_include_directories(${target} PRIVATE
        "${TRITON_SOURCE}/src/libtriton/includes"
        "${TRITON_BUILD}/src/libtriton/includes"
        "${TRITON_CAPSTONE_INCLUDE}")
    target_link_libraries(${target} PRIVATE "${TRITON_BUILD}/src/libtriton/Release/triton.lib")
    add_custom_command(TARGET ${target} POST_BUILD
        COMMAND ${CMAKE_COMMAND} -E copy_if_different
            "${TRITON_BUILD}/src/libtriton/Release/triton.dll"
            "$<TARGET_FILE_DIR:${target}>/triton.dll")
endforeach()
