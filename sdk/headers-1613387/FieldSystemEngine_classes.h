// Class FieldSystemEngine.BoxFalloff
// Size: 0x120 (Inherited: 0xd0)
struct UBoxFalloff : UFieldNodeFloat {
	float Magnitude; // 0xd0(0x04)
	float MinRange; // 0xd4(0x04)
	float MaxRange; // 0xd8(0x04)
	float Default; // 0xdc(0x04)
	struct FTransform Transform; // 0xe0(0x30)
	enum class EFieldFalloffType Falloff; // 0x110(0x01)
	char pad_111[0xf]; // 0x111(0x0f)

	struct UBoxFalloff* SetBoxFalloff(float Magnitude, float MinRange, float MaxRange, float Default, struct FTransform Transform, enum class EFieldFalloffType Falloff); // Function FieldSystemEngine.BoxFalloff.SetBoxFalloff // (Final|Native|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x50d8ee0
};

// Class FieldSystemEngine.CullingField
// Size: 0xe8 (Inherited: 0xd0)
struct UCullingField : UFieldNodeBase {
	struct UFieldNodeBase* Culling; // 0xd0(0x08)
	struct UFieldNodeBase* Field; // 0xd8(0x08)
	enum class EFieldCullingOperationType Operation; // 0xe0(0x01)
	char pad_E1[0x7]; // 0xe1(0x07)

	struct UCullingField* SetCullingField(struct UFieldNodeBase* Culling, struct UFieldNodeBase* Field, enum class EFieldCullingOperationType Operation); // Function FieldSystemEngine.CullingField.SetCullingField // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x50d9130
};

// Class FieldSystemEngine.FieldNodeBase
// Size: 0xd0 (Inherited: 0xd0)
struct UFieldNodeBase : UActorComponent {
};

// Class FieldSystemEngine.FieldNodeFloat
// Size: 0xd0 (Inherited: 0xd0)
struct UFieldNodeFloat : UFieldNodeBase {
};

// Class FieldSystemEngine.FieldNodeInt
// Size: 0xd0 (Inherited: 0xd0)
struct UFieldNodeInt : UFieldNodeBase {
};

// Class FieldSystemEngine.FieldNodeVector
// Size: 0xd0 (Inherited: 0xd0)
struct UFieldNodeVector : UFieldNodeBase {
};

// Class FieldSystemEngine.FieldSystem
// Size: 0x38 (Inherited: 0x28)
struct UFieldSystem : UObject {
	char pad_28[0x10]; // 0x28(0x10)
};

// Class FieldSystemEngine.FieldSystemActor
// Size: 0x250 (Inherited: 0x248)
struct AFieldSystemActor : AActor {
	struct UFieldSystemComponent* FieldSystemComponent; // 0x248(0x08)
};

// Class FieldSystemEngine.FieldSystemComponent
// Size: 0x550 (Inherited: 0x480)
struct UFieldSystemComponent : UPrimitiveComponent {
	struct UFieldSystem* FieldSystem; // 0x480(0x08)
	bool bIsWorldField; // 0x488(0x01)
	bool bIsChaosField; // 0x489(0x01)
	char pad_48A[0x6]; // 0x48a(0x06)
	struct TArray<struct TSoftObjectPtr<AChaosSolverActor>> SupportedSolvers; // 0x490(0x10)
	struct FFieldObjectCommands ConstructionCommands; // 0x4a0(0x30)
	struct FFieldObjectCommands BufferCommands; // 0x4d0(0x30)
	char pad_500[0x50]; // 0x500(0x50)

	void ResetFieldSystem(); // Function FieldSystemEngine.FieldSystemComponent.ResetFieldSystem // (Final|Native|Public|BlueprintCallable) // @ game+0x50d8ec0
	void RemovePersistentFields(); // Function FieldSystemEngine.FieldSystemComponent.RemovePersistentFields // (Final|Native|Public|BlueprintCallable) // @ game+0x50d8ea0
	void ApplyUniformVectorFalloffForce(bool Enabled, struct FVector Position, struct FVector Direction, float Radius, float Magnitude); // Function FieldSystemEngine.FieldSystemComponent.ApplyUniformVectorFalloffForce // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x50d8ce0
	void ApplyStrainField(bool Enabled, struct FVector Position, float Radius, float Magnitude, int32_t iterations); // Function FieldSystemEngine.FieldSystemComponent.ApplyStrainField // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x50d8b10
	void ApplyStayDynamicField(bool Enabled, struct FVector Position, float Radius); // Function FieldSystemEngine.FieldSystemComponent.ApplyStayDynamicField // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x50d89f0
	void ApplyRadialVectorFalloffForce(bool Enabled, struct FVector Position, float Radius, float Magnitude); // Function FieldSystemEngine.FieldSystemComponent.ApplyRadialVectorFalloffForce // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x50d8860
	void ApplyRadialForce(bool Enabled, struct FVector Position, float Magnitude); // Function FieldSystemEngine.FieldSystemComponent.ApplyRadialForce // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x50d8740
	void ApplyPhysicsField(bool Enabled, enum class EFieldPhysicsType Target, struct UFieldSystemMetaData* MetaData, struct UFieldNodeBase* Field); // Function FieldSystemEngine.FieldSystemComponent.ApplyPhysicsField // (Final|Native|Public|BlueprintCallable) // @ game+0x50d85e0
	void ApplyLinearForce(bool Enabled, struct FVector Direction, float Magnitude); // Function FieldSystemEngine.FieldSystemComponent.ApplyLinearForce // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x50d84c0
	void AddPersistentField(bool Enabled, enum class EFieldPhysicsType Target, struct UFieldSystemMetaData* MetaData, struct UFieldNodeBase* Field); // Function FieldSystemEngine.FieldSystemComponent.AddPersistentField // (Final|Native|Public|BlueprintCallable) // @ game+0x50d8360
	void AddFieldCommand(bool Enabled, enum class EFieldPhysicsType Target, struct UFieldSystemMetaData* MetaData, struct UFieldNodeBase* Field); // Function FieldSystemEngine.FieldSystemComponent.AddFieldCommand // (Final|Native|Public|BlueprintCallable) // @ game+0x50d8200
};

// Class FieldSystemEngine.FieldSystemMetaData
// Size: 0xd0 (Inherited: 0xd0)
struct UFieldSystemMetaData : UActorComponent {
};

// Class FieldSystemEngine.FieldSystemMetaDataFilter
// Size: 0xd8 (Inherited: 0xd0)
struct UFieldSystemMetaDataFilter : UFieldSystemMetaData {
	enum class EFieldFilterType FilterType; // 0xd0(0x01)
	char pad_D1[0x7]; // 0xd1(0x07)

	struct UFieldSystemMetaDataFilter* SetMetaDataFilterType(enum class EFieldFilterType FilterType); // Function FieldSystemEngine.FieldSystemMetaDataFilter.SetMetaDataFilterType // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x50d9240
};

// Class FieldSystemEngine.FieldSystemMetaDataIteration
// Size: 0xd8 (Inherited: 0xd0)
struct UFieldSystemMetaDataIteration : UFieldSystemMetaData {
	int32_t iterations; // 0xd0(0x04)
	char pad_D4[0x4]; // 0xd4(0x04)

	struct UFieldSystemMetaDataIteration* SetMetaDataIteration(int32_t iterations); // Function FieldSystemEngine.FieldSystemMetaDataIteration.SetMetaDataIteration // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x50d92d0
};

// Class FieldSystemEngine.FieldSystemMetaDataProcessingResolution
// Size: 0xd8 (Inherited: 0xd0)
struct UFieldSystemMetaDataProcessingResolution : UFieldSystemMetaData {
	enum class EFieldResolutionType ResolutionType; // 0xd0(0x01)
	char pad_D1[0x7]; // 0xd1(0x07)

	struct UFieldSystemMetaDataProcessingResolution* SetMetaDataaProcessingResolutionType(enum class EFieldResolutionType ResolutionType); // Function FieldSystemEngine.FieldSystemMetaDataProcessingResolution.SetMetaDataaProcessingResolutionType // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x50d9240
};

// Class FieldSystemEngine.NoiseField
// Size: 0x110 (Inherited: 0xd0)
struct UNoiseField : UFieldNodeFloat {
	float MinRange; // 0xd0(0x04)
	float MaxRange; // 0xd4(0x04)
	char pad_D8[0x8]; // 0xd8(0x08)
	struct FTransform Transform; // 0xe0(0x30)

	struct UNoiseField* SetNoiseField(float MinRange, float MaxRange, struct FTransform Transform); // Function FieldSystemEngine.NoiseField.SetNoiseField // (Final|Native|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x50d9370
};

// Class FieldSystemEngine.OperatorField
// Size: 0xf0 (Inherited: 0xd0)
struct UOperatorField : UFieldNodeBase {
	float Magnitude; // 0xd0(0x04)
	char pad_D4[0x4]; // 0xd4(0x04)
	struct UFieldNodeBase* RightField; // 0xd8(0x08)
	struct UFieldNodeBase* LeftField; // 0xe0(0x08)
	enum class EFieldOperationType Operation; // 0xe8(0x01)
	char pad_E9[0x7]; // 0xe9(0x07)

	struct UOperatorField* SetOperatorField(float Magnitude, struct UFieldNodeBase* LeftField, struct UFieldNodeBase* RightField, enum class EFieldOperationType Operation); // Function FieldSystemEngine.OperatorField.SetOperatorField // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x50d9500
};

// Class FieldSystemEngine.PlaneFalloff
// Size: 0x100 (Inherited: 0xd0)
struct UPlaneFalloff : UFieldNodeFloat {
	float Magnitude; // 0xd0(0x04)
	float MinRange; // 0xd4(0x04)
	float MaxRange; // 0xd8(0x04)
	float Default; // 0xdc(0x04)
	float Distance; // 0xe0(0x04)
	struct FVector Position; // 0xe4(0x0c)
	struct FVector normal; // 0xf0(0x0c)
	enum class EFieldFalloffType Falloff; // 0xfc(0x01)
	char pad_FD[0x3]; // 0xfd(0x03)

	struct UPlaneFalloff* SetPlaneFalloff(float Magnitude, float MinRange, float MaxRange, float Default, float Distance, struct FVector Position, struct FVector normal, enum class EFieldFalloffType Falloff); // Function FieldSystemEngine.PlaneFalloff.SetPlaneFalloff // (Final|Native|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x50d9660
};

// Class FieldSystemEngine.RadialFalloff
// Size: 0xf8 (Inherited: 0xd0)
struct URadialFalloff : UFieldNodeFloat {
	float Magnitude; // 0xd0(0x04)
	float MinRange; // 0xd4(0x04)
	float MaxRange; // 0xd8(0x04)
	float Default; // 0xdc(0x04)
	float Radius; // 0xe0(0x04)
	struct FVector Position; // 0xe4(0x0c)
	enum class EFieldFalloffType Falloff; // 0xf0(0x01)
	char pad_F1[0x7]; // 0xf1(0x07)

	struct URadialFalloff* SetRadialFalloff(float Magnitude, float MinRange, float MaxRange, float Default, float Radius, struct FVector Position, enum class EFieldFalloffType Falloff); // Function FieldSystemEngine.RadialFalloff.SetRadialFalloff // (Final|Native|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x50d9900
};

// Class FieldSystemEngine.RadialIntMask
// Size: 0xf0 (Inherited: 0xd0)
struct URadialIntMask : UFieldNodeInt {
	float Radius; // 0xd0(0x04)
	struct FVector Position; // 0xd4(0x0c)
	int32_t InteriorValue; // 0xe0(0x04)
	int32_t ExteriorValue; // 0xe4(0x04)
	enum class ESetMaskConditionType SetMaskCondition; // 0xe8(0x01)
	char pad_E9[0x7]; // 0xe9(0x07)

	struct URadialIntMask* SetRadialIntMask(float Radius, struct FVector Position, int32_t InteriorValue, int32_t ExteriorValue, enum class ESetMaskConditionType SetMaskConditionIn); // Function FieldSystemEngine.RadialIntMask.SetRadialIntMask // (Final|Native|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x50d9b50
};

// Class FieldSystemEngine.RadialVector
// Size: 0xe0 (Inherited: 0xd0)
struct URadialVector : UFieldNodeVector {
	float Magnitude; // 0xd0(0x04)
	struct FVector Position; // 0xd4(0x0c)

	struct URadialVector* SetRadialVector(float Magnitude, struct FVector Position); // Function FieldSystemEngine.RadialVector.SetRadialVector // (Final|Native|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x50d9d30
};

// Class FieldSystemEngine.RandomVector
// Size: 0xd8 (Inherited: 0xd0)
struct URandomVector : UFieldNodeVector {
	float Magnitude; // 0xd0(0x04)
	char pad_D4[0x4]; // 0xd4(0x04)

	struct URandomVector* SetRandomVector(float Magnitude); // Function FieldSystemEngine.RandomVector.SetRandomVector // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x50d9e20
};

// Class FieldSystemEngine.ReturnResultsTerminal
// Size: 0xd0 (Inherited: 0xd0)
struct UReturnResultsTerminal : UFieldNodeBase {

	struct UReturnResultsTerminal* SetReturnResultsTerminal(); // Function FieldSystemEngine.ReturnResultsTerminal.SetReturnResultsTerminal // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x50d9eb0
};

// Class FieldSystemEngine.ToFloatField
// Size: 0xd8 (Inherited: 0xd0)
struct UToFloatField : UFieldNodeFloat {
	struct UFieldNodeInt* IntField; // 0xd0(0x08)

	struct UToFloatField* SetToFloatField(struct UFieldNodeInt* IntegerField); // Function FieldSystemEngine.ToFloatField.SetToFloatField // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x50d9ee0
};

// Class FieldSystemEngine.ToIntegerField
// Size: 0xd8 (Inherited: 0xd0)
struct UToIntegerField : UFieldNodeInt {
	struct UFieldNodeFloat* FloatField; // 0xd0(0x08)

	struct UToIntegerField* SetToIntegerField(struct UFieldNodeFloat* FloatField); // Function FieldSystemEngine.ToIntegerField.SetToIntegerField // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x50d9ee0
};

// Class FieldSystemEngine.UniformInteger
// Size: 0xd8 (Inherited: 0xd0)
struct UUniformInteger : UFieldNodeInt {
	int32_t Magnitude; // 0xd0(0x04)
	char pad_D4[0x4]; // 0xd4(0x04)

	struct UUniformInteger* SetUniformInteger(int32_t Magnitude); // Function FieldSystemEngine.UniformInteger.SetUniformInteger // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x50d92d0
};

// Class FieldSystemEngine.UniformScalar
// Size: 0xd8 (Inherited: 0xd0)
struct UUniformScalar : UFieldNodeFloat {
	float Magnitude; // 0xd0(0x04)
	char pad_D4[0x4]; // 0xd4(0x04)

	struct UUniformScalar* SetUniformScalar(float Magnitude); // Function FieldSystemEngine.UniformScalar.SetUniformScalar // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x50d9e20
};

// Class FieldSystemEngine.UniformVector
// Size: 0xe0 (Inherited: 0xd0)
struct UUniformVector : UFieldNodeVector {
	float Magnitude; // 0xd0(0x04)
	struct FVector Direction; // 0xd4(0x0c)

	struct UUniformVector* SetUniformVector(float Magnitude, struct FVector Direction); // Function FieldSystemEngine.UniformVector.SetUniformVector // (Final|Native|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x50d9d30
};

// Class FieldSystemEngine.WaveScalar
// Size: 0xf0 (Inherited: 0xd0)
struct UWaveScalar : UFieldNodeFloat {
	float Magnitude; // 0xd0(0x04)
	struct FVector Position; // 0xd4(0x0c)
	float Wavelength; // 0xe0(0x04)
	float Period; // 0xe4(0x04)
	enum class EWaveFunctionType Function; // 0xe8(0x01)
	enum class EFieldFalloffType Falloff; // 0xe9(0x01)
	char pad_EA[0x6]; // 0xea(0x06)

	struct UWaveScalar* SetWaveScalar(float Magnitude, struct FVector Position, float Wavelength, float Period, float Time, enum class EWaveFunctionType Function, enum class EFieldFalloffType Falloff); // Function FieldSystemEngine.WaveScalar.SetWaveScalar // (Final|Native|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x50d9f80
};

