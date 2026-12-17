// Enum PSOCaching.EPSOCachePreviewMode
enum class EPSOCachePreviewMode : uint8 {
	FrameCount = 0,
	Time = 1,
	EPSOCachePreviewMode_MAX = 2
};

// Enum PSOCaching.EPSOCachingLevelMode
enum class EPSOCachingLevelMode : uint8 {
	Regular = 0,
	DebugFast = 1,
	PredefinedAssets = 2,
	EPSOCachingLevelMode_MAX = 3
};

// ScriptStruct PSOCaching.PreviewAssetTypeData
// Size: 0x20 (Inherited: 0x0)
struct FPreviewAssetTypeData {
	struct FDelegate ActivateDelegate; // 0x0(0x10)
	struct FDelegate ResetDelegate; // 0x10(0x10)
};

