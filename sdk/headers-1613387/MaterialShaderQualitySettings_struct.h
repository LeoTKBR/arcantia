// Enum MaterialShaderQualitySettings.EMobileShadowQuality
enum class EMobileShadowQuality : uint8 {
	NoFiltering = 0,
	PCF_1x1 = 1,
	PCF_2x2 = 2,
	PCF_3x3 = 3,
	EMobileShadowQuality_MAX = 4
};

// ScriptStruct MaterialShaderQualitySettings.MaterialQualityOverrides
// Size: 0x9 (Inherited: 0x0)
struct FMaterialQualityOverrides {
	bool bDiscardQualityDuringCook; // 0x0(0x01)
	bool bEnableOverride; // 0x1(0x01)
	bool bForceFullyRough; // 0x2(0x01)
	bool bForceNonMetal; // 0x3(0x01)
	bool bForceDisableLMDirectionality; // 0x4(0x01)
	bool bForceLQReflections; // 0x5(0x01)
	bool bForceDisablePreintegratedGF; // 0x6(0x01)
	bool bDisableMaterialNormalCalculation; // 0x7(0x01)
	enum class EMobileShadowQuality MobileShadowQuality; // 0x8(0x01)
};

