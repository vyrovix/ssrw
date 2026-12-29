#pragma once
#include <cstddef>
#include <memory>

// What the synchronizer needs from the sync diagram, without Qt.
class SyncDiagramView {
public:
	virtual ~SyncDiagramView() {}
	virtual void AddBlock(size_t channel, double time_begin, double time_end, int red, int green, int blue) = 0;
	virtual void SetCurrentTime(size_t channel, double current_time) = 0;
	virtual void Update() = 0;
};

// creates and shows the diagram window
std::unique_ptr<SyncDiagramView> CreateSyncDiagram();
