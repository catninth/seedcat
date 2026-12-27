#pragma once

#include <array>
#include <atomic>
#include <cstdint>
#include <functional>
#include <memory>

#include <libtorrent/client_data.hpp>
#include <libtorrent/extensions.hpp>
#include <libtorrent/peer_class.hpp>
#include <libtorrent/session_handle.hpp>
#include <libtorrent/torrent_handle.hpp>

namespace engine {

using PriorityClasses = std::array<lt::peer_class_t, 3>;
using PriorityLevel = std::atomic<std::uint8_t>;
using TorrentExtension = std::function<std::shared_ptr<lt::torrent_plugin>(lt::torrent_handle const&, lt::client_data_t)>;

PriorityClasses create_priority_classes(lt::session_handle& session);
TorrentExtension priority_extension(PriorityClasses classes, std::shared_ptr<PriorityLevel> level);

}
