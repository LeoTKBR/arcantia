// ScriptStruct LoadingScreen.LoadingScreenDescription
// Size: 0xa8 (Inherited: 0x0)
struct FLoadingScreenDescription {
	float MinimumLoadingScreenDisplayTime; // 0x0(0x04)
	bool bAutoCompleteWhenLoadingCompletes; // 0x4(0x01)
	bool bMoviesAreSkippable; // 0x5(0x01)
	bool bWaitForManualStop; // 0x6(0x01)
	enum class EMoviePlaybackType PlaybackType; // 0x7(0x01)
	bool bShowUIOverlay; // 0x8(0x01)
	char pad_9[0x7]; // 0x9(0x07)
	struct FText LoadingText; // 0x10(0x18)
	struct FSlateFontInfo LoadingFont; // 0x28(0x58)
	struct TArray<struct FString> MoviePaths; // 0x80(0x10)
	struct TArray<struct FSoftObjectPath> Images; // 0x90(0x10)
	enum class EStretch ImageStretch; // 0xa0(0x01)
	char pad_A1[0x7]; // 0xa1(0x07)
};

