cmake_minimum_required(VERSION 3.20)
project(ferriton_ast_foundation_oracle LANGUAGES CXX)

foreach(required TRITON_SOURCE TRITON_BUILD TRITON_CAPSTONE_INCLUDE)
    if(NOT DEFINED ${required})
        message(FATAL_ERROR "Set ${required} to the pinned oracle location.")
    endif()
endforeach()
find_package(Python3 COMPONENTS Interpreter Development.Module REQUIRED)
Python3_add_library(_ast_foundation_oracle MODULE foundation.cpp)
add_executable(ast_depth depth.cpp)
add_executable(ast_depth_small depth.cpp)
if(MSVC)
    target_link_options(ast_depth PRIVATE /STACK:67108864)
    target_link_options(ast_depth_small PRIVATE /STACK:262144)
endif()
set(fingerprints "")
foreach(source ast/ast.cpp ast/astContext.cpp ast/representations/astRepresentation.cpp
        ast/representations/astSmtRepresentation.cpp ast/representations/astPythonRepresentation.cpp
        ast/representations/astPcodeRepresentation.cpp engines/symbolic/symbolicExpression.cpp
        engines/symbolic/symbolicVariable.cpp arch/memoryAccess.cpp arch/bitsVector.cpp
        includes/triton/ast.hpp includes/triton/astContext.hpp includes/triton/symbolicExpression.hpp
        includes/triton/memoryAccess.hpp includes/triton/astEnums.hpp)
    file(SHA256 "${TRITON_SOURCE}/src/libtriton/${source}" hash)
    string(APPEND fingerprints "${source}=${hash}|")
endforeach()
target_compile_definitions(_ast_foundation_oracle PRIVATE SOURCE_FINGERPRINTS="${fingerprints}")
foreach(target _ast_foundation_oracle ast_depth ast_depth_small)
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
