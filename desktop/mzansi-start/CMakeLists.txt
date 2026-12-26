cmake_minimum_required(VERSION 3.24)
project(mzansi-start VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

include(CTest)

find_package(Qt6 6.10 REQUIRED COMPONENTS Core Gui Qml Quick DBus)
find_package(LayerShellQt 6.6 REQUIRED)

add_executable(mzansi-start
    src/main.cpp
    src/startbackend.cpp
    src/startbackend.hpp
    src/desktopentry.cpp
    src/desktopentry.hpp
    src/themeimageprovider.cpp
    src/themeimageprovider.hpp
    resources.qrc
)
target_compile_features(mzansi-start PRIVATE cxx_std_20)
target_link_libraries(mzansi-start
    PRIVATE
        Qt6::Core
        Qt6::Gui
        Qt6::Qml
        Qt6::Quick
        Qt6::DBus
        LayerShellQt::Interface
)

install(TARGETS mzansi-start RUNTIME DESTINATION bin)
install(FILES data/mzansi-start.desktop DESTINATION share/applications)
install(DIRECTORY data/plasmoid/ DESTINATION share/plasma/plasmoids/org.mzansi.start)

if(BUILD_TESTING)
    find_package(Qt6 6.10 REQUIRED COMPONENTS Test)
    add_executable(test_desktopentry
        tests/test_desktopentry.cpp
        src/desktopentry.cpp
        src/desktopentry.hpp
    )
    target_include_directories(test_desktopentry PRIVATE src)
    target_link_libraries(test_desktopentry PRIVATE Qt6::Core Qt6::Test)
    add_test(NAME mzansi_start_desktopentry COMMAND test_desktopentry)
endif()
