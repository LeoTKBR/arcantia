// ScriptStruct ControlMapper.ActionToGameLogicInfo
// Size: 0xc (Inherited: 0xc)
struct FActionToGameLogicInfo : FInputToGameLogicInfo {
};

// ScriptStruct ControlMapper.AxisToGameLogicInfo
// Size: 0x1c (Inherited: 0xc)
struct FAxisToGameLogicInfo : FInputToGameLogicInfo {
	struct FName_GameLogicVarFloat FloatVarName; // 0xc(0x08)
	float EnterValue; // 0x14(0x04)
	float ExitValue; // 0x18(0x04)
};

// ScriptStruct ControlMapper.BlueprintCustomInputAxisDelegateBinding
// Size: 0x14 (Inherited: 0x4)
struct FBlueprintCustomInputAxisDelegateBinding : FBlueprintInputDelegateBinding {
	struct FName InputAxisName; // 0x4(0x08)
	struct FName FunctionNameToBind; // 0xc(0x08)
};

// ScriptStruct ControlMapper.CustomBlueprintAnalogInputDelegateBinding
// Size: 0x30 (Inherited: 0x18)
struct FCustomBlueprintAnalogInputDelegateBinding : FBlueprintInputActionDelegateBinding {
	struct UWatcherRecord* WatcherRecord; // 0x18(0x08)
	struct FSplitWindow SplitWindow; // 0x20(0x08)
	bool bUsesGameLogic; // 0x28(0x01)
	char pad_29[0x7]; // 0x29(0x07)
};

// ScriptStruct ControlMapper.CustomBlueprintInputDelegateBinding
// Size: 0x30 (Inherited: 0x18)
struct FCustomBlueprintInputDelegateBinding : FBlueprintInputActionDelegateBinding {
	struct UWatcherRecord* WatcherRecord; // 0x18(0x08)
	struct FSplitWindow SplitWindow; // 0x20(0x08)
	bool bUsesGameLogic; // 0x28(0x01)
	char pad_29[0x7]; // 0x29(0x07)
};

// ScriptStruct ControlMapper.CustomBlueprintStickInputDelegateBinding
// Size: 0x30 (Inherited: 0x18)
struct FCustomBlueprintStickInputDelegateBinding : FBlueprintInputActionDelegateBinding {
	struct UWatcherRecord* WatcherRecord; // 0x18(0x08)
	struct FSplitWindow SplitWindow; // 0x20(0x08)
	bool bUsesGameLogic; // 0x28(0x01)
	char pad_29[0x7]; // 0x29(0x07)
};

// Enum ControlMapper.EInputContextLogicType
enum class EInputContextLogicType : uint8 {
	Binary = 0,
	Fuzzy = 1,
	EInputContextLogicType_MAX = 2
};

// ScriptStruct ControlMapper.InputContextWithType
// Size: 0xc (Inherited: 0x0)
struct FInputContextWithType {
	struct FName ContextName; // 0x0(0x08)
	enum class EInputContextLogicType ContextLogicType; // 0x8(0x01)
	bool bInitialValue; // 0x9(0x01)
	bool bDebugValueChange; // 0xa(0x01)
	char pad_B[0x1]; // 0xb(0x01)
};

// ScriptStruct ControlMapper.InputContextWithTypeDef
// Size: 0xc (Inherited: 0x0)
struct FInputContextWithTypeDef {
	struct FName ContextName; // 0x0(0x08)
	enum class EInputContextLogicType ContextLogicType; // 0x8(0x01)
	bool bInitialValue; // 0x9(0x01)
	bool bDebugValueChange; // 0xa(0x01)
	char pad_B[0x1]; // 0xb(0x01)
};

// ScriptStruct ControlMapper.InputFilter
// Size: 0x8 (Inherited: 0x0)
struct FInputFilter {
	struct FName FilterName; // 0x0(0x08)
};

// ScriptStruct ControlMapper.InputFilterDef
// Size: 0x18 (Inherited: 0x0)
struct FInputFilterDef {
	struct FName FilterName; // 0x0(0x08)
	struct TArray<struct FName> LogicElements; // 0x8(0x10)
};

// ScriptStruct ControlMapper.InputToGameLogicInfo
// Size: 0xc (Inherited: 0x0)
struct FInputToGameLogicInfo {
	struct FName_GameLogicVarBool BoolVarName; // 0x0(0x08)
	bool bExecuteWhenPaused; // 0x8(0x01)
	char pad_9[0x3]; // 0x9(0x03)
};

// ScriptStruct ControlMapper.Name_ControlMapperAction
// Size: 0x8 (Inherited: 0x8)
struct FName_ControlMapperAction : FName_GameLogicElement {
};

// ScriptStruct ControlMapper.Name_ControlMapperAxis
// Size: 0x8 (Inherited: 0x8)
struct FName_ControlMapperAxis : FName_GameLogicElement {
};

// ScriptStruct ControlMapper.SplitWindow
// Size: 0x8 (Inherited: 0x0)
struct FSplitWindow {
	float QueueOffsetTime; // 0x0(0x04)
	bool bQueueStickDirection; // 0x4(0x01)
	char pad_5[0x3]; // 0x5(0x03)
};

