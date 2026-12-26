# Scripts from Unity (our own notes)

What `crates/real_script/csharp/unity` can do. Not a guide any more: the owner does not want a page about another
engine (2026-12-26). The C# guide has a short part about it.

Many C# scripts written for Unity work here as they are. Save the file into the
project's `scripts` folder, add it to an object, and play. There is no package to
install: `using UnityEngine;` at the top of a file is all it takes, and scripts
without that line stay as described in [Scripting in C#](../docs/csharp.md).

**A Real Engine has no connection to Unity Technologies.** Unity is a trademark of
that company, which neither made nor checked any of this. The names are there so that
you can bring your own scripts along. Behind them is this engine and code written for
it, not Unity's. Assets from Unity's store have terms of their own, so
read them before you use such a script or model here.

```csharp
using UnityEngine;

public class PlayerController : MonoBehaviour
{
    [SerializeField] private float speed = 5f;
    [SerializeField] private float jumpForce = 6f;
    private Rigidbody rb;

    private void Awake() => rb = GetComponent<Rigidbody>();

    private void Update()
    {
        if (Input.GetButtonDown("Jump") && Physics.Raycast(transform.position, Vector3.down, 0.6f))
            rb.AddForce(Vector3.up * jumpForce, ForceMode.VelocityChange);
    }

    private void FixedUpdate() =>
        rb.velocity = new Vector3(Input.GetAxis("Horizontal") * speed, rb.velocity.y, Input.GetAxis("Vertical") * speed);
}
```

Only scripts come along. Scenes, prefabs, materials and animations of a Unity project
are made anew in the editor. Models as `.glb` or `.gltf`, images and sounds can be
used again. What [Scripting in C#](../docs/csharp.md#what-you-need) says about the .NET SDK,
browsers and phones is true for these scripts as well.

## What works unchanged

| Part | Names |
| --- | --- |
| **Functions that are called** | `Awake`, `OnEnable`, `Start` (also as a coroutine), `FixedUpdate`, `Update`, `LateUpdate`, `OnDisable`, `OnDestroy`, in this order, private ones too |
| **Touching** | `OnCollisionEnter`, `Stay` and `Exit`, `OnTriggerEnter`, `Stay` and `Exit`, all of them also in 2D, `OnMouseDown` and the others for the mouse |
| **Objects** | `Instantiate` for prefabs and objects of the scene, `Destroy` with a delay, `SetActive`, `Find`, `FindWithTag`, `FindObjectOfType`, `DontDestroyOnLoad`, `SendMessage`, `new GameObject`, `CreatePrimitive` |
| **Components** | `GetComponent`, `TryGetComponent`, `GetComponentInChildren`, `InParent`, `AddComponent`, `enabled`, `[RequireComponent]`, also with interfaces and your own scripts |
| **Places** | `transform`: position, rotation, `localScale`, `eulerAngles`, `forward`, `right`, `up`, `Translate`, `Rotate`, `RotateAround`, `LookAt`, `parent`, `Find`, `GetChild`, `foreach`, `TransformPoint` |
| **Time** | `Time`, `timeScale`, coroutines with `WaitForSeconds`, `WaitUntil`, `WaitForFixedUpdate` and others, `Invoke`, `InvokeRepeating` |
| **Physics** | `Rigidbody`, `Rigidbody2D`, the box, sphere, capsule and circle colliders, `CharacterController`, `Raycast`, `RaycastAll`, `SphereCast`, `OverlapSphere`, `Physics2D.OverlapCircle`, `BoxCast` and others, layer masks |
| **Finding ways** | `NavMeshAgent` with `SetDestination`, `remainingDistance`, `isStopped`, `velocity`, `Warp` and others, `NavMesh.SamplePosition`, `CalculatePath` and `Raycast`, `NavMeshObstacle`. [Nothing has to be baked](../docs/walking.md) |
| **Input** | `GetKey`, `GetAxis`, `GetButton`, the mouse, `Cursor.lockState`. The axes and buttons are those of a new Unity project: `Horizontal`, `Vertical`, `Mouse X`, `Mouse Y`, `Mouse ScrollWheel`, `Jump`, `Fire1` to `Fire3`, `Submit` and `Cancel` |
| **Numbers** | `Vector2`, `Vector3`, `Quaternion`, `Color`, `Mathf`, `Random`, `Bounds`, `Rect`, `Ray`, `AnimationCurve` |
| **Interface** | `TextMeshProUGUI`, `Text`, `Button.onClick`, `Slider`, `Toggle`, `Image.fillAmount`, input fields and dropdowns, `CanvasGroup.alpha`, `UnityEvent` |
| **The rest** | `Debug.Log`, `SceneManager.LoadScene`, `PlayerPrefs`, `JsonUtility`, `AudioSource`, `Camera.main` with `ScreenPointToRay`, `Light`, `SpriteRenderer.flipX`, `ParticleSystem.Play`, `Animator.SetBool` and others |
| **The inspector** | Public fields and private ones with `[SerializeField]`, `[HideInInspector]`, `[Range]` and `[Min]`, lists, enums, colors, and classes with `[Serializable]`. `[Header]`, `[Tooltip]` and `[Space]` are accepted, but not shown |

The engine's own functions are there as well. `gameObject.Entity` is the object that
the [script functions](../docs/script-api.md) are about, and scripts of both kinds can use
each other in one game.

## What is different

**Forward.** In Unity, forward is +Z. In this engine it is -Z, which is also where
cameras look and where models face. Scripts from Unity never notice: whatever they
read or write is mirrored on the way, so `transform.forward`, `LookAt` and turns
to the right do what they did. The editor and scripts of the other kind show the
engine's own numbers: an object at Z = -5 in the editor is at `position.z == 5` for a
script from Unity. A `Vector3` in the inspector of such a script counts as Unity
does. In 2D, X, Y and turning are the same, and a larger Z is further back for
the script and closer in the editor.

| In Unity | Here |
| --- | --- |
| A field for an object, prefab or component is filled by dragging | Write its name into the field: `Player`, `Body/Hand` or the name of a prefab. For a list, `Left, Right`. What is inside the script's own object is found first |
| Tags | The engine has none. The tag is the object's name without a number at its end, so `Enemy (3)` and `Enemy 3` have the tag `Enemy`. `CompareTag` is also true for the whole name, and scripts can set `tag` |
| Layers have names | They only have numbers, those of the Collider. `1 << 3` is the layer 3, and a `LayerMask` in the inspector is the sum of such numbers. An empty one (0) hits nothing in Unity; here it stands for everything but the object itself |
| `Instantiate` names a copy `Bullet(Clone)` | The name stays `Bullet` |
| A copy of an object of the scene has all changes | It has those of its components and the fields that Unity saves. What a prefab brought along begins as in the prefab |
| `mass` can be set | It comes from the Collider's size and density. `AddForce` with `ForceMode.Impulse` divides by it as usual, so use `VelocityChange` or change the density if things fly too far or not at all |
| `CharacterController.Move` moves at once | It becomes the speed of the next step, so the object is there a moment later |
| `Input.GetAxis("Mouse X")` | About the same, but compare the speed of looking around |
| `Light.intensity`, sizes of texts and `ParticleSystem` | They have the engine's own measure, so set them anew in the inspector |
| `SceneManager.LoadScene(1)` | Scenes have names, not numbers. The number of the scene that is open works, to begin again |
| `Cursor.visible` | The mouse is only hidden while `Cursor.lockState` is `Locked` |
| `ScriptableObject` as a file | There are no such files. `CreateInstance` works in scripts |
| Changing a script while the game runs starts it again | It goes on with its values. Coroutines end, and `OnEnable` is called to start them again |

## What is missing

If the engine cannot do something, the script does not start, and the console names
the line and what to write instead:

`scripts/Enemy.cs:14: A Real Engine has no NavMeshSurface. Where agents can walk is worked out by itself …`

| Missing | Instead |
| --- | --- |
| The Input System package (`InputAction`, `Keyboard.current`) | `Input.GetAxis`, `Input.GetButtonDown`, which also know gamepads |
| `NavMeshSurface`, baking | Nothing to do: [where agents can walk](../docs/walking.md) is worked out by itself |
| `RenderTexture`, `targetTexture`, culling mask | The components [CameraPicture and Layers](../docs/cameras.md) |
| `OffMeshLink`, `NavMeshLink` | The component [NavLink](../docs/walking.md#jumps-and-ladders) |
| Areas and costs of a `NavMeshAgent`, `avoidancePriority` | `NavMeshObstacle` keeps agents away from a place |
| Cinemachine | A script that moves the camera in `LateUpdate` |
| `material.color`, `Shader`, `Mesh` | Other materials by name, or `Entity.SetShader` for [your own shaders](../docs/shaders.md) |
| Joints | Children of an object |
| `WheelCollider` | [CarPhysics](../docs/landscape.md#driving) and `Entity.Drive` |
| `LineRenderer`, `TrailRenderer` | Thin cubes, particles |
| `Tilemap`, `TileBase` | [Tilemap](../docs/2d.md#levels-painted-with-tiles) and `Tiles.Set`, `Tiles.Get`, `Tiles.Remove` |
| `OnGUI`, `GUILayout`, layout groups, `RectTransform` | The engine's [interface](../docs/interface.md) |
| Several fingers, `Input.touches` | The first finger acts as the mouse |
| Contact points of a collision | `relativeVelocity`, or a `Raycast` |
| `LayerMask.NameToLayer` | The layer's number |
| `Rigidbody.centerOfMass`, `Physics.IgnoreCollision` | The Collider's offset, and its layers |
| Scripts for Unity's editor (`using UnityEditor;`) | Leave them out, or put them between `#if UNITY_EDITOR` and `#endif` |

This list is not complete, since Unity has thousands of names. For others, the
compiler says that it does not know them. An assistant can help to translate them:
the engine's own functions are in the [list of all functions](../docs/script-api.md).

## If something does not work

- **A field is empty.** The console names the empty fields of the script when it
  fails with `Object reference not set to an instance of an object`.
- **A name means the wrong thing.** The engine and Unity share some names, such as
  `Input` and `Time`. In files with `using UnityEngine;` they mean Unity's, and
  `RealEngine.Input` is the engine's.
- **The code editor underlines such names**, although the game runs. It does not know
  this rule. A line such as `using Input = UnityEngine.Input;` at the top helps.
- **The class has another name than the file.** They have to be the same, as in Unity.
