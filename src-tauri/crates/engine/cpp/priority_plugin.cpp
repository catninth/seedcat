#include "cpp/priority_plugin.hpp"

#include <algorithm>
#include <utility>

#include <libtorrent/aux_/session_interface.hpp>
#include <libtorrent/aux_/torrent.hpp>

namespace engine {

namespace {

constexpr std::array<int, 3> bandwidth_shares{1, 16, 128};
constexpr std::array<char const*, 3> class_names{"low", "normal", "high"};

class PriorityPlugin final : public lt::torrent_plugin {
public:
    PriorityPlugin(lt::torrent_handle handle, PriorityClasses classes, std::shared_ptr<PriorityLevel> level)
        : handle_(std::move(handle)), classes_(classes), level_(std::move(level)) {
        apply();
    }

    void tick() override { apply(); }

private:
    void apply() {
        std::size_t const wanted = std::min<std::size_t>(level_->load(), classes_.size() - 1);
        if (wanted == applied_) return;
        auto const torrent = handle_.native_handle();
        if (!torrent) return;
        auto& pool = torrent->session().peer_classes();
        for (auto const existing : classes_) torrent->remove_class(pool, existing);
        torrent->add_class(pool, classes_[wanted]);
        applied_ = wanted;
    }

    lt::torrent_handle handle_;
    PriorityClasses classes_;
    std::shared_ptr<PriorityLevel> level_;
    std::size_t applied_ = std::tuple_size_v<PriorityClasses>;
};

}

PriorityClasses create_priority_classes(lt::session_handle& session) {
    PriorityClasses classes{};
    for (std::size_t index = 0; index < classes.size(); ++index) {
        classes[index] = session.create_peer_class(class_names[index]);
        auto info = session.get_peer_class(classes[index]);
        info.upload_priority = bandwidth_shares[index];
        info.download_priority = bandwidth_shares[index];
        session.set_peer_class(classes[index], info);
    }
    return classes;
}

TorrentExtension priority_extension(PriorityClasses classes, std::shared_ptr<PriorityLevel> level) {
    return [classes, level = std::move(level)](lt::torrent_handle const& handle, lt::client_data_t) {
        return std::make_shared<PriorityPlugin>(handle, classes, level);
    };
}

}
