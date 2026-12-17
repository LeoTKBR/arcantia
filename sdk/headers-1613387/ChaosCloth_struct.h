// ScriptStruct ChaosCloth.ChaosClothWeightedValue
// Size: 0x8 (Inherited: 0x0)
struct FChaosClothWeightedValue {
	float Low; // 0x0(0x04)
	float High; // 0x4(0x04)
};

// Enum ChaosCloth.EChaosClothTetherMode
enum class EChaosClothTetherMode : uint8 {
	FastTetherFastLength = 0,
	AccurateTetherFastLength = 1,
	AccurateTetherAccurateLength = 2,
	MaxChaosClothTetherMode = 3,
	EChaosClothTetherMode_MAX = 4
};

// Enum ChaosCloth.EChaosWeightMapTarget
enum class EChaosWeightMapTarget : uint8 {
	None = 0,
	MaxDistance = 1,
	BackstopDistance = 2,
	BackstopRadius = 3,
	AnimDriveStiffness = 4,
	AnimDriveDamping = 5,
	TetherStiffness = 6,
	EChaosWeightMapTarget_MAX = 7
};

