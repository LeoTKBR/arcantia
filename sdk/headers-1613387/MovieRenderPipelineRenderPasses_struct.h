// Enum MovieRenderPipelineRenderPasses.EEXRCompressionFormat
enum class EEXRCompressionFormat : uint8 {
	None = 0,
	PIZ = 1,
	ZIP = 2,
	EEXRCompressionFormat_MAX = 3
};

// ScriptStruct MovieRenderPipelineRenderPasses.MoviePipelinePostProcessPass
// Size: 0x30 (Inherited: 0x0)
struct FMoviePipelinePostProcessPass {
	bool bEnabled; // 0x0(0x01)
	char pad_1[0x7]; // 0x1(0x07)
	struct TSoftObjectPtr<UMaterialInterface> Material; // 0x8(0x28)
};

