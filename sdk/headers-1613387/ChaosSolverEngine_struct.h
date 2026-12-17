// ScriptStruct ChaosSolverEngine.BreakEventCallbackWrapper
// Size: 0x40 (Inherited: 0x0)
struct FBreakEventCallbackWrapper {
	char pad_0[0x40]; // 0x0(0x40)
};

// ScriptStruct ChaosSolverEngine.ChaosBreakEvent
// Size: 0x30 (Inherited: 0x0)
struct FChaosBreakEvent {
	struct UPrimitiveComponent* Component; // 0x0(0x08)
	struct FVector Location; // 0x8(0x0c)
	struct FVector Velocity; // 0x14(0x0c)
	struct FVector AngularVelocity; // 0x20(0x0c)
	float Mass; // 0x2c(0x04)
};

// ScriptStruct ChaosSolverEngine.ChaosDebugSubstepControl
// Size: 0x3 (Inherited: 0x0)
struct FChaosDebugSubstepControl {
	bool bPause; // 0x0(0x01)
	bool bSubstep; // 0x1(0x01)
	bool bStep; // 0x2(0x01)
};

// ScriptStruct ChaosSolverEngine.ChaosHandlerSet
// Size: 0x58 (Inherited: 0x0)
struct FChaosHandlerSet {
	char pad_0[0x8]; // 0x0(0x08)
	struct TSet<struct UObject*> ChaosHandlers; // 0x8(0x50)
};

// ScriptStruct ChaosSolverEngine.ChaosPhysicsCollisionInfo
// Size: 0x70 (Inherited: 0x0)
struct FChaosPhysicsCollisionInfo {
	struct UPrimitiveComponent* Component; // 0x0(0x08)
	struct UPrimitiveComponent* OtherComponent; // 0x8(0x08)
	struct FVector Location; // 0x10(0x0c)
	struct FVector normal; // 0x1c(0x0c)
	struct FVector AccumulatedImpulse; // 0x28(0x0c)
	struct FVector Velocity; // 0x34(0x0c)
	struct FVector OtherVelocity; // 0x40(0x0c)
	struct FVector AngularVelocity; // 0x4c(0x0c)
	struct FVector OtherAngularVelocity; // 0x58(0x0c)
	float Mass; // 0x64(0x04)
	float OtherMass; // 0x68(0x04)
	char pad_6C[0x4]; // 0x6c(0x04)
};

// ScriptStruct ChaosSolverEngine.ChaosRemovalCompletedEvent
// Size: 0x8 (Inherited: 0x0)
struct FChaosRemovalCompletedEvent {
	struct UPrimitiveComponent* Component; // 0x0(0x08)
};

// ScriptStruct ChaosSolverEngine.ChaosRemovalEvent
// Size: 0x18 (Inherited: 0x0)
struct FChaosRemovalEvent {
	struct UPrimitiveComponent* Component; // 0x0(0x08)
	struct FVector Location; // 0x8(0x0c)
	float Mass; // 0x14(0x04)
};

// Enum ChaosSolverEngine.EClusterConnectionTypeEnum
enum class EClusterConnectionTypeEnum : uint8 {
	Chaos_PointImplicit = 0,
	Chaos_DelaunayTriangulation = 1,
	Chaos_MinimalSpanningSubsetDelaunayTriangulation = 2,
	Chaos_PointImplicitAugmentedWithMinimalDelaunay = 3,
	Chaos_None = 4,
	Chaos_EClsuterCreationParameters_Max = 5,
	Chaos_MAX = 6
};

// ScriptStruct ChaosSolverEngine.RemovalEventCallbackWrapper
// Size: 0x40 (Inherited: 0x0)
struct FRemovalEventCallbackWrapper {
	char pad_0[0x40]; // 0x0(0x40)
};

