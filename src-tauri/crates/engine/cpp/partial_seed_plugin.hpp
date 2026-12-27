#pragma once

#include <memory>

#include <libtorrent/client_data.hpp>
#include <libtorrent/extensions.hpp>
#include <libtorrent/torrent_handle.hpp>

namespace engine {

std::shared_ptr<lt::torrent_plugin> create_partial_seed_plugin(lt::torrent_handle const& handle, lt::client_data_t);

}
