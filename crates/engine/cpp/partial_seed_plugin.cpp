#include "cpp/partial_seed_plugin.hpp"

#include <algorithm>
#include <utility>

#include <libtorrent/announce_entry.hpp>
#include <libtorrent/aux_/torrent.hpp>

namespace engine {

namespace {

bool is_partial_seed(lt::aux::torrent const& torrent) {
    return torrent.is_finished() && !torrent.is_seed();
}

bool has_reported_start(lt::aux::torrent const& torrent) {
    auto const trackers = torrent.trackers();
    return std::any_of(trackers.begin(), trackers.end(), [](auto const& tracker) {
        return std::any_of(tracker.endpoints.begin(), tracker.endpoints.end(), [](auto const& endpoint) {
            return std::any_of(endpoint.info_hashes.begin(), endpoint.info_hashes.end(), [](auto const& announce) { return announce.start_sent; });
        });
    });
}

class PartialSeedPlugin final : public lt::torrent_plugin {
public:
    explicit PartialSeedPlugin(lt::torrent_handle handle) : handle_(std::move(handle)) {}

    bool on_resume() override {
        auto const torrent = handle_.native_handle();
        if (!torrent || !torrent->are_files_checked() || !is_partial_seed(*torrent)) return false;
        torrent->set_announce_to_trackers(false);
        torrent->start_announcing();
        start_pending_ = true;
        report_start(*torrent);
        return false;
    }

    void on_files_checked() override {
        auto const torrent = handle_.native_handle();
        if (!torrent || torrent->is_paused()) return;
        start_pending_ = is_partial_seed(*torrent);
        torrent->set_announce_to_trackers(!start_pending_);
    }

    void on_state(lt::torrent_status::state_t state) override {
        if (state == lt::torrent_status::finished) start_pending_ = true;
    }

    void tick() override {
        if (!start_pending_) return;
        auto const torrent = handle_.native_handle();
        if (torrent) report_start(*torrent);
    }

private:
    void report_start(lt::aux::torrent& torrent) {
        if (torrent.is_paused() || !torrent.are_files_checked()) {
            start_pending_ = false;
            return;
        }
        start_pending_ = is_partial_seed(torrent) && !has_reported_start(torrent);
        torrent.set_announce_to_trackers(true);
        torrent.announce_with_tracker(start_pending_ ? lt::event_t::started : lt::event_t::none);
        if (start_pending_) torrent.set_announce_to_trackers(false);
    }

    lt::torrent_handle handle_;
    bool start_pending_ = false;
};

}

std::shared_ptr<lt::torrent_plugin> create_partial_seed_plugin(lt::torrent_handle const& handle, lt::client_data_t) {
    return std::make_shared<PartialSeedPlugin>(handle);
}

}
