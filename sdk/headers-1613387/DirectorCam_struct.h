// Enum DirectorCam.ELogoImageOption
enum class ELogoImageOption : uint8 {
	PhotoModeLogoType0 = 0,
	PhotoModeLogoType1 = 1,
	PhotoModeLogoType2 = 2,
	PhotoModeLogoType3 = 3,
	PhotoModeLogoType4 = 4,
	PhotoModeLogoType5 = 5,
	ELogoImageOption_MAX = 6
};

// Enum DirectorCam.ELogoPositionOption
enum class ELogoPositionOption : uint8 {
	PhotoModeLogoPosTopLeft = 0,
	PhotoModeLogoPosTopCentre = 1,
	PhotoModeLogoPosTopRight = 2,
	PhotoModeLogoPosBottomLeft = 3,
	PhotoModeLogoPosBottomCentre = 4,
	PhotoModeLogoPosBottomRight = 5,
	ELogoPositionOption_MAX = 6
};

// ScriptStruct DirectorCam.PhotoModeFrame
// Size: 0x40 (Inherited: 0x0)
struct FPhotoModeFrame {
	struct FString FrameName; // 0x0(0x10)
	struct TSoftObjectPtr<UTexture2D> FrameImage; // 0x10(0x28)
	float LogoVerticalPadding; // 0x38(0x04)
	float LogoHorizontalPadding; // 0x3c(0x04)
};

// ScriptStruct DirectorCam.PhotoModeLogo
// Size: 0x38 (Inherited: 0x0)
struct FPhotoModeLogo {
	struct FString FLogoName; // 0x0(0x10)
	struct TSoftObjectPtr<UTexture2D> LogoImage; // 0x10(0x28)
};

// ScriptStruct DirectorCam.PhotoModePose
// Size: 0x40 (Inherited: 0x0)
struct FPhotoModePose {
	struct FString PoseName; // 0x0(0x10)
	struct TSoftObjectPtr<UAnimSequenceBase> PoseAnimation; // 0x10(0x28)
	bool bShouldEquipWand; // 0x38(0x01)
	char pad_39[0x7]; // 0x39(0x07)
};

// ScriptStruct DirectorCam.PhotoModePostProcessEntry
// Size: 0x40 (Inherited: 0x0)
struct FPhotoModePostProcessEntry {
	struct FString FilterName; // 0x0(0x10)
	struct TSoftObjectPtr<UPhotoModePostProcess> Filter; // 0x10(0x28)
	bool bShouldHideFilterStrengthSlider; // 0x38(0x01)
	char pad_39[0x7]; // 0x39(0x07)
};

