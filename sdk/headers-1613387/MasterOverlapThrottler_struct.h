// ScriptStruct MasterOverlapThrottler.MasterOverlapThrottlerSettings
// Size: 0x10 (Inherited: 0x0)
struct FMasterOverlapThrottlerSettings {
	float NoOverlapEventsRadiusMeters; // 0x0(0x04)
	struct TWeakObjectPtr<struct AActor> ComparisonActor; // 0x4(0x08)
	bool bManageOverlapsEnabled; // 0xc(0x01)
	bool bManageCollisionEnabled; // 0xd(0x01)
	bool bPhysicsCollisionsEnabled; // 0xe(0x01)
	char pad_F[0x1]; // 0xf(0x01)
};

// ScriptStruct MasterOverlapThrottler.MasterOverlapThrottlerTracker
// Size: 0x2c (Inherited: 0x0)
struct FMasterOverlapThrottlerTracker {
	struct FMasterOverlapThrottlerSettings Settings; // 0x0(0x10)
	struct FVector LastLocationComparisonActor; // 0x10(0x0c)
	struct FVector LastLocationPrimitveComponent; // 0x1c(0x0c)
	char bDisableThrottling : 1; // 0x28(0x01)
	char pad_28_1 : 7; // 0x28(0x01)
	enum class ECollisionEnabled OriginalCollisionType; // 0x29(0x01)
	char pad_2A[0x2]; // 0x2a(0x02)
};

