cmake_minimum_required(VERSION 3.24)
project(mzansi_toolchain_smoke VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_AUTOMOC ON)

include(CTest)

find_package(Qt6 6.10 REQUIRED COMPONENTS Core Gui Qml Quick Test)
find_package(KF6Config 6.24 REQUIRED)
find_package(KF6CoreAddons 6.24 REQUIRED)

qt_standard_project_setup(REQUIRES 6.10)

add_library(mzansi_smoke_bridge STATIC
    src/smoke_bridge.cpp
    src/smoke_bridge.hpp
)
target_include_directories(mzansi_smoke_bridge PUBLIC src)
target_link_libraries(mzansi_smoke_bridge
    PUBLIC Qt6::Core
    PRIVATE KF6::ConfigCore KF6::CoreAddons
)
target_compile_features(mzansi_smoke_bridge PUBLIC cxx_std_20)

add_executable(smoke_qml_test tests/test_smoke.cpp)
target_link_libraries(smoke_qml_test
    PRIVATE mzansi_smoke_bridge Qt6::Test Qt6::Qml Qt6::Quick Qt6::Gui
)
target_compile_definitions(smoke_qml_test PRIVATE
    MZANSI_SMOKE_QML="${CMAKE_CURRENT_SOURCE_DIR}/qml/Main.qml"
)

add_test(NAME mzansi_toolchain_qml_smoke COMMAND smoke_qml_test)
set_tests_properties(mzansi_toolchain_qml_smoke PROPERTIES
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen"
)
