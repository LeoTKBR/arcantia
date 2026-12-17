// ScriptStruct AnimationSharing.AnimationSetup
// Size: 0x18 (Inherited: 0x0)
struct FAnimationSetup {
	struct UAnimSequence* AnimSequence; // 0x0(0x08)
	struct UObject* AnimBlueprint; // 0x8(0x08)
	struct FPerPlatformInt NumRandomizedInstances; // 0x10(0x04)
	struct FPerPlatformBool Enabled; // 0x14(0x01)
	char pad_15[0x3]; // 0x15(0x03)
};

// ScriptStruct AnimationSharing.AnimationSharingScalability
// Size: 0x10 (Inherited: 0x0)
struct FAnimationSharingScalability {
	struct FPerPlatformBool UseBlendTransitions; // 0x0(0x01)
	char pad_1[0x3]; // 0x1(0x03)
	struct FPerPlatformFloat BlendSignificanceValue; // 0x4(0x04)
	struct FPerPlatformInt MaximumNumberConcurrentBlends; // 0x8(0x04)
	struct FPerPlatformFloat TickSignificanceValue; // 0xc(0x04)
};

// ScriptStruct AnimationSharing.AnimationStateEntry
// Size: 0x30 (Inherited: 0x0)
struct FAnimationStateEntry {
	char State; // 0x0(0x01)
	char pad_1[0x7]; // 0x1(0x07)
	struct TArray<struct FAnimationSetup> AnimationSetups; // 0x8(0x10)
	bool bOnDemand; // 0x18(0x01)
	bool bAdditive; // 0x19(0x01)
	char pad_1A[0x2]; // 0x1a(0x02)
	float BlendTime; // 0x1c(0x04)
	bool bReturnToPreviousState; // 0x20(0x01)
	bool bSetNextState; // 0x21(0x01)
	char NextState; // 0x22(0x01)
	char pad_23[0x1]; // 0x23(0x01)
	struct FPerPlatformInt MaximumNumberOfConcurrentInstances; // 0x24(0x04)
	float WiggleTimePercentage; // 0x28(0x04)
	bool bRequiresCurves; // 0x2c(0x01)
	char pad_2D[0x3]; // 0x2d(0x03)
};

// ScriptStruct AnimationSharing.PerSkeletonAnimationSharingSetup
// Size: 0x38 (Inherited: 0x0)
struct FPerSkeletonAnimationSharingSetup {
	struct USkeleton* Skeleton; // 0x0(0x08)
	struct USkeletalMesh* SkeletalMesh; // 0x8(0x08)
	struct UObject* BlendAnimBlueprint; // 0x10(0x08)
	struct UObject* AdditiveAnimBlueprint; // 0x18(0x08)
	struct UObject* StateProcessorClass; // 0x20(0x08)
	struct TArray<struct FAnimationStateEntry> AnimationStates; // 0x28(0x10)
};

// ScriptStruct AnimationSharing.TickAnimationSharingFunction
// Size: 0x48 (Inherited: 0x40)
struct FTickAnimationSharingFunction : FTickFunction {
	char pad_40[0x8]; // 0x40(0x08)
};

